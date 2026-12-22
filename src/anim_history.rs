//! Snapshot undo/redo for the character animation and skill tree editors.

use eframe::egui;
use sas_parser::char_def::{Animation, CharDef, Frame, KeyFrame, Part};
use sas_parser::sas1::char_def::Sas1CharDef;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistorySignature {
    pub continuous: bool,
    pub pointer_down: bool,
    pub pointer_released: bool,
    pub focused: u64,
}

/// History gesture signature shared by egui editors. Pointer drags and edits inside a focused
/// text field merge into one undo step. Focused buttons must not merge edits.
pub fn ui_history_signature(ctx: &egui::Context) -> HistorySignature {
    let pointer_down = ctx.input(|input| input.pointer.any_down());
    let pointer_released = ctx.input(|input| input.pointer.any_released());
    let focused = if pointer_down || !ctx.text_edit_focused() {
        0
    } else {
        ctx.memory(|memory| {
            memory.focused().map_or(0, |id| {
                let mut hasher = DefaultHasher::new();
                id.hash(&mut hasher);
                hasher.finish()
            })
        })
    };
    HistorySignature {
        continuous: pointer_down || focused != 0,
        pointer_down,
        pointer_released,
        focused,
    }
}

#[derive(Clone, Copy)]
struct CoalesceState {
    signature: HistorySignature,
    time: f64,
}

#[derive(Clone)]
pub struct AnimHistory<T> {
    undo: Vec<(T, u64)>,
    redo: Vec<(T, u64)>,
    limit: usize,
    coalesce: Option<CoalesceState>,
    last_snapshot: Option<(T, u64)>,
}

impl<T> Default for AnimHistory<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: 100,
            coalesce: None,
            last_snapshot: None,
        }
    }
}

impl<T: Clone> AnimHistory<T> {
    pub fn reset(&mut self, current: T, hash: u64) {
        self.undo.clear();
        self.redo.clear();
        self.coalesce = None;
        self.last_snapshot = Some((current, hash));
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
        self.trim_undo();
    }

    fn trim_undo(&mut self) {
        if self.undo.len() > self.limit {
            let overflow = self.undo.len() - self.limit;
            self.undo.drain(0..overflow);
        }
    }

    /// Consume the current state and record it if the content hash changed.
    pub fn observe(
        &mut self,
        current: &T,
        hash: u64,
        signature: HistorySignature,
        time: f64,
    ) -> bool {
        self.observe_lazy(hash, || current.clone(), signature, time)
    }

    /// Hash-first variant of `observe` for large snapshots. The closure only runs when the state
    /// actually changed or when recording the first snapshot.
    pub fn observe_lazy<F: FnOnce() -> T>(
        &mut self,
        hash: u64,
        current: F,
        signature: HistorySignature,
        time: f64,
    ) -> bool {
        let Some(previous_hash) = self.last_snapshot.as_ref().map(|(_, hash)| *hash) else {
            self.last_snapshot = Some((current(), hash));
            return false;
        };
        if previous_hash == hash {
            if !signature.continuous {
                self.coalesce = None;
            }
            return false;
        }

        let same_continuous = signature.continuous
            && self
                .coalesce
                .is_some_and(|state| {
                    // Holding the pointer still does not end a drag.
                    state.signature == signature && (signature.pointer_down || time - state.time <= 1.0)
                });
        let release_tail = signature.pointer_released
            && self
                .coalesce
                .is_some_and(|state| state.signature.pointer_down);
        if (same_continuous || release_tail)
            && self.undo.last().is_some_and(|(_, before)| *before == hash)
        {
            // A canceled gesture is back where it began, so it is not a step.
            self.undo.pop();
            self.coalesce = None;
        } else if same_continuous || release_tail {
            if let Some(state) = self.coalesce.as_mut() {
                state.time = time;
            }
            if release_tail {
                self.coalesce = None;
            }
        } else {
            let previous = self
                .last_snapshot
                .as_ref()
                .map(|(value, _)| value.clone())
                .expect("last_snapshot checked above");
            self.undo.push((previous, previous_hash));
            self.trim_undo();
            self.redo.clear();
            self.coalesce = if signature.continuous {
                Some(CoalesceState { signature, time })
            } else {
                None
            };
        }
        self.last_snapshot = Some((current(), hash));
        true
    }

    pub fn undo(&mut self, current: &T, current_hash: u64) -> Option<T> {
        let (previous, previous_hash) = self.undo.pop()?;
        self.redo.push((current.clone(), current_hash));
        self.coalesce = None;
        self.last_snapshot = Some((previous.clone(), previous_hash));
        Some(previous)
    }

    pub fn redo(&mut self, current: &T, current_hash: u64) -> Option<T> {
        let (next, next_hash) = self.redo.pop()?;
        self.undo.push((current.clone(), current_hash));
        self.trim_undo();
        self.coalesce = None;
        self.last_snapshot = Some((next.clone(), next_hash));
        Some(next)
    }
}

fn hash_part(part: &Part, hasher: &mut DefaultHasher) {
    part.idx.hash(hasher);
    part.location.0.to_bits().hash(hasher);
    part.location.1.to_bits().hash(hasher);
    part.rotation.to_bits().hash(hasher);
    part.scaling.0.to_bits().hash(hasher);
    part.scaling.1.to_bits().hash(hasher);
    part.flip.hash(hasher);
    part.parent.hash(hasher);
    part.parent_loc_offset.0.to_bits().hash(hasher);
    part.parent_loc_offset.1.to_bits().hash(hasher);
    part.parent_rotation_offset.to_bits().hash(hasher);
}

fn hash_frame(frame: &Frame, hasher: &mut DefaultHasher) {
    frame.parts.len().hash(hasher);
    for part in &frame.parts {
        hash_part(part, hasher);
    }
}

fn hash_keyframe(keyframe: &KeyFrame, hasher: &mut DefaultHasher) {
    keyframe.frame_ref.hash(hasher);
    keyframe.duration.hash(hasher);
    keyframe.lerp.hash(hasher);
    keyframe.scripts.hash(hasher);
}

fn hash_animation(animation: &Animation, hasher: &mut DefaultHasher) {
    animation.name.hash(hasher);
    animation.key_frames.len().hash(hasher);
    for keyframe in &animation.key_frames {
        hash_keyframe(keyframe, hasher);
    }
}

pub fn char_def_hash(char_def: &CharDef) -> u64 {
    let mut hasher = DefaultHasher::new();
    char_def.name.hash(&mut hasher);
    char_def.path.hash(&mut hasher);
    char_def.tex_name.hash(&mut hasher);
    char_def.spec_tex.hash(&mut hasher);
    char_def.animations.len().hash(&mut hasher);
    for animation in &char_def.animations {
        hash_animation(animation, &mut hasher);
    }
    char_def.frames.len().hash(&mut hasher);
    for frame in &char_def.frames {
        hash_frame(frame, &mut hasher);
    }
    hasher.finish()
}

pub fn sas1_char_def_hash(char_def: &Sas1CharDef) -> u64 {
    let mut hasher = DefaultHasher::new();
    char_def.name.hash(&mut hasher);
    char_def.path.hash(&mut hasher);
    char_def.tex_name.hash(&mut hasher);
    char_def.spec_tex.hash(&mut hasher);
    char_def.animations.len().hash(&mut hasher);
    for animation in &char_def.animations {
        animation.is_some().hash(&mut hasher);
        if let Some(animation) = animation {
            hash_animation(animation, &mut hasher);
        }
    }
    char_def.frames.len().hash(&mut hasher);
    for frame in &char_def.frames {
        frame.is_some().hash(&mut hasher);
        if let Some(frame) = frame {
            hash_frame(frame, &mut hasher);
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signature(continuous: bool, pointer_down: bool) -> HistorySignature {
        HistorySignature {
            continuous,
            pointer_down,
            pointer_released: false,
            focused: 0,
        }
    }

    #[test]
    fn observe_undo_redo_round_trip() {
        let mut history = AnimHistory::default();
        history.reset(0u32, 0);
        assert!(history.observe(&1, 1, signature(false, false), 0.0));
        assert_eq!(history.undo(&1, 1), Some(0));
        assert_eq!(history.redo(&0, 0), Some(1));
    }

    #[test]
    fn continuous_changes_coalesce_and_limit_trims() {
        let mut history = AnimHistory::default();
        history.set_limit(2);
        history.reset(0u32, 0);
        for value in 1..=3 {
            history.observe(
                &value,
                value as u64,
                signature(true, true),
                value as f64 * 0.1,
            );
        }
        assert_eq!(history.undo(&3, 3), Some(0));
        history.observe(&4, 4, signature(false, false), 2.0);
        history.observe(&5, 5, signature(false, false), 3.0);
        assert_eq!(history.undo(&5, 5), Some(4));
        assert_eq!(history.undo(&4, 4), Some(0));
        assert!(history.undo(&0, 0).is_none());
    }

    #[test]
    fn drag_release_tail_stays_in_the_same_undo_step() {
        let mut history = AnimHistory::default();
        history.reset(0u32, 0);
        let down = HistorySignature {
            continuous: true,
            pointer_down: true,
            pointer_released: false,
            focused: 0,
        };
        history.observe(&1, 1, down, 0.0);
        let released = HistorySignature {
            continuous: false,
            pointer_down: false,
            pointer_released: true,
            focused: 0,
        };
        history.observe(&2, 2, released, 0.1);
        assert_eq!(history.undo(&2, 2), Some(0));
    }

    #[test]
    fn reset_clears_history_and_undo_updates_last_snapshot() {
        let mut history = AnimHistory::default();
        history.reset(10u32, 10);
        history.observe(&11, 11, signature(false, false), 0.0);
        assert_eq!(history.undo(&11, 11), Some(10));
        assert!(!history.observe(&10, 10, signature(false, false), 1.0));
        history.reset(20u32, 20);
        assert!(!history.can_undo());
        assert!(!history.can_redo());
    }

    fn part(idx: i32, x: f32) -> Part {
        Part {
            idx,
            location: (x, 0.0),
            ..Default::default()
        }
    }

    fn char_def() -> CharDef {
        CharDef {
            name: "hero".to_string(),
            path: "hero".to_string(),
            tex_name: "hero".to_string(),
            spec_tex: 0,
            animations: vec![Animation {
                name: "idle".to_string(),
                key_frames: vec![KeyFrame {
                    frame_ref: 0,
                    duration: 1,
                    lerp: false,
                    scripts: vec!["play a".to_string()],
                }],
            }],
            frames: vec![Frame {
                parts: vec![part(1, 0.0)],
            }],
        }
    }

    #[test]
    fn char_def_hash_changes_for_all_major_edits() {
        let base = char_def();
        let base_hash = char_def_hash(&base);
        let mut changed = base.clone();
        changed.frames[0].parts[0].location.0 = 2.0;
        assert_ne!(base_hash, char_def_hash(&changed));
        let mut changed = base.clone();
        changed.animations[0].key_frames[0].scripts[0] = "play b".to_string();
        assert_ne!(base_hash, char_def_hash(&changed));
        let mut changed = base;
        changed.animations[0].name = "run".to_string();
        assert_ne!(base_hash, char_def_hash(&changed));
    }
}
