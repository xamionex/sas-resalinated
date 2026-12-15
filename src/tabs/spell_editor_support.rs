//! Theme palette and undo history helpers for the spell script editor.

use crate::config::NodeEditorTheme;
use crate::script::graph::GraphScript;
use eframe::egui::{Color32, Style, Visuals};
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct NodePalette {
    pub overlay_bg: Color32,
    pub separator: Color32,
    pub canvas_bg: Color32,
    pub grid: Color32,
    pub node_body: Color32,
    pub node_border: Color32,
    pub node_event: Color32,
    pub node_function: Color32,
    pub node_call: Color32,
    pub node_flow: Color32,
    pub node_control: Color32,
    pub node_value: Color32,
    pub header_text: Color32,
    pub selected: Color32,
    pub modified: Color32,
    pub exec_link: Color32,
    pub value_link: Color32,
    pub exec_port: Color32,
    pub value_port: Color32,
    pub socket_empty: Color32,
    pub temp_link: Color32,
    pub quick_connect: Color32,
    pub knife: Color32,
    pub box_fill: Color32,
    pub box_stroke: Color32,
    pub error_text: Color32,
    pub validation_title: Color32,
    pub validation_line: Color32,
    pub status: Color32,
}

impl NodePalette {
    pub fn for_visuals(visuals: &Visuals) -> Self {
        if visuals.dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn dark() -> Self {
        Self {
            overlay_bg: Color32::from_rgb(18, 20, 26),
            separator: Color32::from_rgb(55, 60, 72),
            canvas_bg: Color32::from_rgb(24, 26, 32),
            grid: Color32::from_rgb(31, 34, 42),
            node_body: Color32::from_rgb(42, 45, 54),
            node_border: Color32::from_rgb(82, 88, 104),
            node_event: Color32::from_rgb(36, 96, 108),
            node_function: Color32::from_rgb(96, 70, 130),
            node_call: Color32::from_rgb(52, 86, 132),
            node_flow: Color32::from_rgb(138, 96, 44),
            node_control: Color32::from_rgb(98, 72, 118),
            node_value: Color32::from_rgb(52, 110, 84),
            header_text: Color32::WHITE,
            selected: Color32::YELLOW,
            modified: Color32::from_rgb(235, 165, 80),
            exec_link: Color32::from_rgb(170, 180, 198),
            value_link: Color32::from_rgb(105, 178, 140),
            exec_port: Color32::from_rgb(220, 225, 236),
            value_port: Color32::from_rgb(112, 200, 156),
            socket_empty: Color32::from_rgb(30, 33, 40),
            temp_link: Color32::from_rgb(255, 205, 110),
            quick_connect: Color32::from_rgb(255, 160, 80),
            knife: Color32::from_rgb(255, 80, 80),
            box_fill: Color32::from_rgba_unmultiplied(90, 150, 255, 35),
            box_stroke: Color32::from_rgb(110, 170, 255),
            error_text: Color32::from_rgb(255, 140, 140),
            validation_title: Color32::from_rgb(255, 140, 120),
            validation_line: Color32::from_rgb(255, 140, 130),
            status: Color32::from_rgb(170, 220, 170),
        }
    }

    pub fn light() -> Self {
        Self {
            overlay_bg: Color32::from_rgb(233, 237, 243),
            separator: Color32::from_rgb(186, 195, 208),
            canvas_bg: Color32::from_rgb(244, 246, 250),
            grid: Color32::from_rgb(226, 231, 239),
            node_body: Color32::from_rgb(252, 253, 255),
            node_border: Color32::from_rgb(161, 173, 191),
            node_event: Color32::from_rgb(38, 112, 128),
            node_function: Color32::from_rgb(112, 76, 154),
            node_call: Color32::from_rgb(61, 104, 165),
            node_flow: Color32::from_rgb(154, 101, 37),
            node_control: Color32::from_rgb(120, 84, 148),
            node_value: Color32::from_rgb(56, 127, 97),
            header_text: Color32::WHITE,
            selected: Color32::from_rgb(176, 106, 0),
            modified: Color32::from_rgb(196, 102, 0),
            exec_link: Color32::from_rgb(82, 95, 117),
            value_link: Color32::from_rgb(38, 131, 94),
            exec_port: Color32::from_rgb(71, 84, 105),
            value_port: Color32::from_rgb(31, 125, 88),
            socket_empty: Color32::from_rgb(252, 253, 255),
            temp_link: Color32::from_rgb(176, 106, 0),
            quick_connect: Color32::from_rgb(191, 92, 15),
            knife: Color32::from_rgb(198, 40, 40),
            box_fill: Color32::from_rgba_unmultiplied(47, 111, 235, 28),
            box_stroke: Color32::from_rgb(47, 111, 235),
            error_text: Color32::from_rgb(180, 35, 24),
            validation_title: Color32::from_rgb(180, 35, 24),
            validation_line: Color32::from_rgb(180, 35, 24),
            status: Color32::from_rgb(31, 122, 77),
        }
    }
}

#[derive(Clone)]
pub struct EditorVisuals {
    pub palette: NodePalette,
    pub style: Arc<Style>,
}

pub fn editor_visuals(base_style: &Style, mode: NodeEditorTheme) -> EditorVisuals {
    let mut style = base_style.clone();
    match mode {
        NodeEditorTheme::FollowUi => {}
        NodeEditorTheme::Dark => style.visuals = Visuals::dark(),
        NodeEditorTheme::Light => style.visuals = Visuals::light(),
    }
    let palette = NodePalette::for_visuals(&style.visuals);
    EditorVisuals {
        palette,
        style: Arc::new(style),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistorySignature {
    pub continuous: bool,
    pub pointer_down: bool,
    pub focused: u64,
}

#[derive(Clone, Debug)]
struct CoalesceState {
    signature: HistorySignature,
    time: f64,
}

#[derive(Clone, Debug)]
pub struct EditHistory {
    undo: Vec<GraphScript>,
    redo: Vec<GraphScript>,
    limit: usize,
    coalesce: Option<CoalesceState>,
}

impl Default for EditHistory {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: crate::config::default_spell_editor_history_limit(),
            coalesce: None,
        }
    }
}

impl EditHistory {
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

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn reset(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.coalesce = None;
    }

    pub fn break_coalesce(&mut self) {
        self.coalesce = None;
    }

    pub fn record(&mut self, before: GraphScript, signature: HistorySignature, time: f64) {
        let merging = signature.continuous
            && self.coalesce.as_ref().is_some_and(|state| {
                state.signature == signature && time - state.time <= 1.0
            });
        if merging {
            if let Some(state) = self.coalesce.as_mut() {
                state.time = time;
            }
            return;
        }
        self.undo.push(before);
        self.trim_undo();
        self.redo.clear();
        self.coalesce = if signature.continuous {
            Some(CoalesceState { signature, time })
        } else {
            None
        };
    }

    pub fn undo(&mut self, current: &GraphScript) -> Option<GraphScript> {
        let previous = self.undo.pop()?;
        self.redo.push(current.clone());
        self.coalesce = None;
        Some(previous)
    }

    pub fn redo(&mut self, current: &GraphScript) -> Option<GraphScript> {
        let next = self.redo.pop()?;
        self.undo.push(current.clone());
        self.trim_undo();
        self.coalesce = None;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(marker: f32) -> GraphScript {
        let mut script = GraphScript::default();
        script.id = format!("s{marker}");
        script.name = marker.to_string();
        script
    }

    #[test]
    fn undo_redo_round_trip_and_redo_clears_on_new_action() {
        let mut history = EditHistory::default();
        let s0 = script(0.0);
        let s1 = script(1.0);
        let s2 = script(2.0);
        history.record(s0.clone(), HistorySignature::default(), 0.0);
        assert_eq!(history.undo(&s1), Some(s0.clone()));
        assert_eq!(history.redo(&s0), Some(s1.clone()));
        history.record(s1.clone(), HistorySignature::default(), 1.0);
        assert!(!history.can_redo());
        assert_eq!(history.undo(&s2), Some(s1));
    }

    #[test]
    fn history_limit_trims_oldest_and_zero_is_clamped() {
        let mut history = EditHistory::default();
        history.set_limit(2);
        for i in 0..4 {
            history.record(script(i as f32), HistorySignature::default(), 0.0);
        }
        let current = script(9.0);
        assert_eq!(history.undo(&current), Some(script(3.0)));
        assert_eq!(history.undo(&script(3.0)), Some(script(2.0)));
        assert!(history.undo(&script(2.0)).is_none());
        history.set_limit(0);
        history.record(script(4.0), HistorySignature::default(), 0.0);
        history.record(script(5.0), HistorySignature::default(), 0.0);
        assert_eq!(history.undo(&script(6.0)), Some(script(5.0)));
        assert!(history.undo(&script(5.0)).is_none());
    }

    #[test]
    fn continuous_changes_coalesce_into_one_undo_step() {
        let mut history = EditHistory::default();
        let signature = HistorySignature {
            continuous: true,
            pointer_down: true,
            focused: 0,
        };
        history.record(script(0.0), signature, 0.0);
        history.record(script(1.0), signature, 0.2);
        history.record(script(2.0), signature, 0.4);
        assert_eq!(history.undo(&script(3.0)), Some(script(0.0)));
    }

    #[test]
    fn immediate_actions_do_not_coalesce() {
        let mut history = EditHistory::default();
        history.record(script(0.0), HistorySignature::default(), 0.0);
        history.record(script(1.0), HistorySignature::default(), 0.1);
        assert_eq!(history.undo(&script(2.0)), Some(script(1.0)));
        assert_eq!(history.undo(&script(1.0)), Some(script(0.0)));
    }

    #[test]
    fn light_palette_headers_have_contrast_for_white_text() {
        fn luminance(color: Color32) -> f32 {
            fn channel(value: u8) -> f32 {
                let c = value as f32 / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            }
            0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
        }
        let palette = NodePalette::light();
        let white = 1.0;
        for header in [
            palette.node_event,
            palette.node_function,
            palette.node_call,
            palette.node_flow,
            palette.node_control,
            palette.node_value,
        ] {
            let contrast = (white + 0.05) / (luminance(header) + 0.05);
            assert!(contrast >= 3.0, "contrast {contrast} for {header:?}");
        }
        assert!(luminance(palette.canvas_bg) > luminance(palette.selected));
    }
}
