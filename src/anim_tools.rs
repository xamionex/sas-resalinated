//! Shared model operations for the animation editors.

use sas_parser::char_def::{Animation, Frame, Part};
use std::f32::consts::{PI, TAU};

pub const MAX_PARTS: usize = 32;

/// Normalize an angle to [-PI, PI].
pub fn normalize_angle(angle: f32) -> f32 {
    if !angle.is_finite() {
        return angle;
    }
    let mut a = angle.rem_euclid(TAU);
    if a > PI {
        a -= TAU;
    }
    a
}

/// Signed shortest delta from one angle to another, in [-PI, PI].
pub fn shortest_angle_delta(from: f32, to: f32) -> f32 {
    normalize_angle(to - from)
}

/// Interpolate between two angles along the shortest path.
pub fn lerp_angle(from: f32, to: f32, t: f32) -> f32 {
    from + shortest_angle_delta(from, to) * t
}

fn average_angles(previous: f32, current: f32, next: f32) -> f32 {
    let d_previous = shortest_angle_delta(current, previous);
    let d_next = shortest_angle_delta(current, next);
    current + (d_previous + d_next) / 3.0
}

fn apply_parent_transform(
    parent: (f32, f32, f32),
    offset: (f32, f32),
    rotation_offset: f32,
) -> (f32, f32, f32) {
    let (cos_r, sin_r) = (parent.2.cos(), parent.2.sin());
    let x = parent.0 + cos_r * offset.0 - sin_r * offset.1;
    let y = parent.1 + sin_r * offset.0 + cos_r * offset.1;
    (x, y, parent.2 + rotation_offset)
}

fn raw_transform(part: &Part) -> (f32, f32, f32) {
    (part.location.0, part.location.1, part.rotation)
}

/// Check whether `parent` can become the parent of `child` without creating an invalid hierarchy.
pub fn can_parent(frame: &Frame, child: usize, parent: usize) -> bool {
    let parts_len = frame.parts.len();
    if child >= parts_len || parent >= parts_len || child == parent {
        return false;
    }

    let mut current = parent;
    let mut steps = 0;
    while current < parts_len {
        if current == child {
            return false;
        }
        let next = frame.parts[current].parent;
        if next < 0 {
            return true;
        }
        let next = next as usize;
        if next >= parts_len {
            return false;
        }
        current = next;
        steps += 1;
        if steps > parts_len {
            return false;
        }
    }
    false
}

/// Resolve world transforms for every part through parent chains, guarding cycles.
pub fn resolved_transforms(frame: &Frame) -> Vec<(f32, f32, f32)> {
    let parts_len = frame.parts.len();
    let mut resolved: Vec<Option<(f32, f32, f32)>> = vec![None; parts_len];
    let mut state = vec![0u8; parts_len];
    for i in 0..parts_len {
        resolve_part(i, &frame.parts, &mut resolved, &mut state);
    }
    resolved
        .into_iter()
        .map(|t| t.unwrap_or((0.0, 0.0, 0.0)))
        .collect()
}

fn resolve_part(
    index: usize,
    parts: &[Part],
    resolved: &mut [Option<(f32, f32, f32)>],
    state: &mut [u8],
) -> (f32, f32, f32) {
    if let Some(transform) = resolved[index] {
        return transform;
    }
    if state[index] == 1 {
        // Break parent cycles by treating the repeated part as a root.
        return raw_transform(&parts[index]);
    }

    state[index] = 1;
    let part = &parts[index];
    let transform = if part.parent >= 0 {
        let parent_index = part.parent as usize;
        if parent_index < parts.len() && parent_index != index {
            let parent = resolve_part(parent_index, parts, resolved, state);
            apply_parent_transform(parent, part.parent_loc_offset, part.parent_rotation_offset)
        } else {
            raw_transform(part)
        }
    } else {
        raw_transform(part)
    };

    state[index] = 2;
    resolved[index] = Some(transform);
    transform
}

fn refresh_part_world(frame: &mut Frame, index: usize) {
    let transforms = resolved_transforms(frame);
    if let Some(&transform) = transforms.get(index) {
        let part = &mut frame.parts[index];
        part.location = (transform.0, transform.1);
        part.rotation = transform.2;
    }
}

/// Recompute direct and indirect child locations and rotations from the parent transform.
pub fn update_children(frame: &mut Frame, parent: usize) {
    let parts_len = frame.parts.len();
    if parent >= parts_len {
        return;
    }
    let mut seen = vec![false; parts_len];
    seen[parent] = true;
    update_children_inner(frame, parent, &mut seen);
}

fn update_children_inner(frame: &mut Frame, parent: usize, seen: &mut [bool]) {
    let parent_transform = {
        let part = &frame.parts[parent];
        (part.location.0, part.location.1, part.rotation)
    };

    let mut children = Vec::new();
    for i in 0..frame.parts.len() {
        if !seen[i] && frame.parts[i].parent == parent as i32 {
            children.push(i);
        }
    }

    for child in children {
        if seen[child] {
            continue;
        }
        seen[child] = true;
        let (offset, rotation_offset) = {
            let part = &frame.parts[child];
            (part.parent_loc_offset, part.parent_rotation_offset)
        };
        let transform = apply_parent_transform(parent_transform, offset, rotation_offset);
        let part = &mut frame.parts[child];
        part.location = (transform.0, transform.1);
        part.rotation = transform.2;
        update_children_inner(frame, child, seen);
    }
}

/// Set or clear a part's parent while preserving its current world transform.
pub fn set_parent(frame: &mut Frame, child: usize, parent: Option<usize>) -> Result<(), String> {
    let parts_len = frame.parts.len();
    if child >= parts_len {
        return Err(format!("Part index {} out of range", child));
    }

    match parent {
        Some(parent_index) => {
            if parent_index >= parts_len {
                return Err(format!("Parent index {} out of range", parent_index));
            }
            if !can_parent(frame, child, parent_index) {
                return Err(format!(
                    "Cannot parent part {} to {}: self parent or cycle",
                    child, parent_index
                ));
            }

            let transforms = resolved_transforms(frame);
            let child_world = transforms[child];
            let parent_world = transforms[parent_index];
            let dx = child_world.0 - parent_world.0;
            let dy = child_world.1 - parent_world.1;
            let (cos_inv, sin_inv) = ((-parent_world.2).cos(), (-parent_world.2).sin());
            let local_x = dx * cos_inv - dy * sin_inv;
            let local_y = dx * sin_inv + dy * cos_inv;

            let part = &mut frame.parts[child];
            part.parent = parent_index as i32;
            part.parent_loc_offset = (local_x, local_y);
            part.parent_rotation_offset = child_world.2 - parent_world.2;
            part.location = (child_world.0, child_world.1);
            part.rotation = child_world.2;
            update_children(frame, child);
        }
        None => {
            let transforms = resolved_transforms(frame);
            let world = transforms[child];
            let part = &mut frame.parts[child];
            part.location = (world.0, world.1);
            part.rotation = world.2;
            part.parent = -1;
            part.parent_loc_offset = (0.0, 0.0);
            part.parent_rotation_offset = 0.0;
            update_children(frame, child);
        }
    }
    Ok(())
}

/// Move a part by a world-space delta.
pub fn move_part(frame: &mut Frame, index: usize, dx: f32, dy: f32) -> Result<(), String> {
    if index >= frame.parts.len() {
        return Err(format!("Part index {} out of range", index));
    }

    let parent = frame.parts[index].parent;
    if parent < 0 {
        frame.parts[index].location.0 += dx;
        frame.parts[index].location.1 += dy;
    } else {
        let parent_index = parent as usize;
        if parent_index >= frame.parts.len() {
            return Err(format!("Part {} has invalid parent {}", index, parent));
        }
        let parent_rotation = resolved_transforms(frame)[parent_index].2;
        let (cos_inv, sin_inv) = ((-parent_rotation).cos(), (-parent_rotation).sin());
        let local_dx = dx * cos_inv - dy * sin_inv;
        let local_dy = dx * sin_inv + dy * cos_inv;
        frame.parts[index].parent_loc_offset.0 += local_dx;
        frame.parts[index].parent_loc_offset.1 += local_dy;
        refresh_part_world(frame, index);
    }

    update_children(frame, index);
    Ok(())
}

/// Rotate a part by a delta in radians.
pub fn rotate_part(frame: &mut Frame, index: usize, delta: f32) -> Result<(), String> {
    if index >= frame.parts.len() {
        return Err(format!("Part index {} out of range", index));
    }

    let parent = frame.parts[index].parent;
    if parent < 0 {
        frame.parts[index].rotation += delta;
    } else {
        let parent_index = parent as usize;
        if parent_index >= frame.parts.len() {
            return Err(format!("Part {} has invalid parent {}", index, parent));
        }
        frame.parts[index].parent_rotation_offset += delta;
        refresh_part_world(frame, index);
    }

    update_children(frame, index);
    Ok(())
}

/// Multiply a part's scaling and refresh children.
pub fn scale_part(
    frame: &mut Frame,
    index: usize,
    scale_x: f32,
    scale_y: f32,
) -> Result<(), String> {
    if index >= frame.parts.len() {
        return Err(format!("Part index {} out of range", index));
    }
    let part = &mut frame.parts[index];
    part.scaling.0 *= scale_x;
    part.scaling.1 *= scale_y;
    update_children(frame, index);
    Ok(())
}

/// Swap two parts' draw order and remap parent indices that referenced them.
pub fn swap_parts(frame: &mut Frame, a: usize, b: usize) -> Result<(), String> {
    let parts_len = frame.parts.len();
    if a >= parts_len || b >= parts_len {
        return Err(format!("Part index out of range: {}, {}", a, b));
    }
    if a == b {
        return Ok(());
    }

    frame.parts.swap(a, b);
    for part in &mut frame.parts {
        if part.parent == a as i32 {
            part.parent = b as i32;
        } else if part.parent == b as i32 {
            part.parent = a as i32;
        }
    }
    Ok(())
}

/// Remove a part, remapping parent indices and orphaning its children.
pub fn remove_part(frame: &mut Frame, index: usize) -> Result<(), String> {
    if index >= frame.parts.len() {
        return Err(format!("Part index {} out of range", index));
    }

    let transforms = resolved_transforms(frame);
    for i in 0..frame.parts.len() {
        if i == index {
            continue;
        }
        let parent = frame.parts[i].parent;
        if parent == index as i32 {
            let world = transforms[i];
            let part = &mut frame.parts[i];
            part.location = (world.0, world.1);
            part.rotation = world.2;
            part.parent = -1;
            part.parent_loc_offset = (0.0, 0.0);
            part.parent_rotation_offset = 0.0;
        } else if parent > index as i32 {
            frame.parts[i].parent -= 1;
        }
    }
    frame.parts.remove(index);
    Ok(())
}

/// Insert a copy of a part after the source when below MAX_PARTS.
pub fn duplicate_part(frame: &mut Frame, index: usize) -> Option<usize> {
    if index >= frame.parts.len() || frame.parts.len() >= MAX_PARTS {
        return None;
    }
    let copy = frame.parts[index].clone();
    let inserted = index + 1;
    frame.parts.insert(inserted, copy);
    Some(inserted)
}

/// Copy transform fields from a matching part in another frame and refresh children.
pub fn copy_part_transform(target: &mut Frame, source: &Frame, index: usize) -> bool {
    if index >= target.parts.len() || index >= source.parts.len() {
        return false;
    }
    let source_part = &source.parts[index];
    let target_part = &target.parts[index];
    if source_part.idx != target_part.idx || source_part.flip != target_part.flip {
        return false;
    }

    let source_part = source_part.clone();
    let target_part = &mut target.parts[index];
    target_part.location = source_part.location;
    target_part.rotation = source_part.rotation;
    target_part.scaling = source_part.scaling;
    target_part.parent = source_part.parent;
    target_part.parent_loc_offset = source_part.parent_loc_offset;
    target_part.parent_rotation_offset = source_part.parent_rotation_offset;
    update_children(target, index);
    true
}

/// Average matching part fields across previous, current and next frames.
pub fn lerp_part_with_neighbors(
    previous: &Frame,
    current: &mut Frame,
    next: &Frame,
    index: usize,
) -> bool {
    if index >= previous.parts.len() || index >= current.parts.len() || index >= next.parts.len() {
        return false;
    }

    let previous_part = &previous.parts[index];
    let current_part = &current.parts[index];
    let next_part = &next.parts[index];
    if previous_part.idx != current_part.idx
        || next_part.idx != current_part.idx
        || previous_part.flip != current_part.flip
        || next_part.flip != current_part.flip
    {
        return false;
    }

    let location = (
        (previous_part.location.0 + current_part.location.0 + next_part.location.0) / 3.0,
        (previous_part.location.1 + current_part.location.1 + next_part.location.1) / 3.0,
    );
    let scaling = (
        (previous_part.scaling.0 + current_part.scaling.0 + next_part.scaling.0) / 3.0,
        (previous_part.scaling.1 + current_part.scaling.1 + next_part.scaling.1) / 3.0,
    );
    let rotation = average_angles(
        previous_part.rotation,
        current_part.rotation,
        next_part.rotation,
    );
    let same_parent =
        previous_part.parent == current_part.parent && next_part.parent == current_part.parent;
    let parent_loc_offset = if same_parent {
        Some((
            (previous_part.parent_loc_offset.0
                + current_part.parent_loc_offset.0
                + next_part.parent_loc_offset.0)
                / 3.0,
            (previous_part.parent_loc_offset.1
                + current_part.parent_loc_offset.1
                + next_part.parent_loc_offset.1)
                / 3.0,
        ))
    } else {
        None
    };
    let parent_rotation_offset = if same_parent {
        Some(average_angles(
            previous_part.parent_rotation_offset,
            current_part.parent_rotation_offset,
            next_part.parent_rotation_offset,
        ))
    } else {
        None
    };

    let part = &mut current.parts[index];
    part.location = location;
    part.scaling = scaling;
    part.rotation = rotation;
    if let Some(offset) = parent_loc_offset {
        part.parent_loc_offset = offset;
    }
    if let Some(rotation_offset) = parent_rotation_offset {
        part.parent_rotation_offset = rotation_offset;
    }
    update_children(current, index);
    true
}

fn count_frame_refs<'a>(
    animations: impl Iterator<Item = &'a Animation>,
    frame_count: usize,
) -> Vec<usize> {
    let mut usage = vec![0usize; frame_count];
    for animation in animations {
        for keyframe in &animation.key_frames {
            if keyframe.frame_ref >= 0 {
                let index = keyframe.frame_ref as usize;
                if index < frame_count {
                    usage[index] += 1;
                }
            }
        }
    }
    usage
}

pub fn frame_usage_optional(animations: &[Option<Animation>], frame_count: usize) -> Vec<usize> {
    count_frame_refs(animations.iter().filter_map(|a| a.as_ref()), frame_count)
}

pub fn frame_usage_contiguous(animations: &[Animation], frame_count: usize) -> Vec<usize> {
    count_frame_refs(animations.iter(), frame_count)
}

pub fn duplicate_frame(frame: &Frame) -> Frame {
    frame.clone()
}

fn optional_frame_referenced(animations: &[Option<Animation>], frame_ref: i32) -> bool {
    animations
        .iter()
        .filter_map(|a| a.as_ref())
        .any(|a| a.key_frames.iter().any(|k| k.frame_ref == frame_ref))
}

fn contiguous_frame_referenced(animations: &[Animation], frame_ref: i32) -> bool {
    animations
        .iter()
        .any(|a| a.key_frames.iter().any(|k| k.frame_ref == frame_ref))
}

fn shift_optional_refs_up(animations: &mut [Option<Animation>], insert_at: usize) {
    for animation in animations.iter_mut().flatten() {
        for keyframe in &mut animation.key_frames {
            if keyframe.frame_ref >= insert_at as i32 {
                keyframe.frame_ref += 1;
            }
        }
    }
}

pub fn insert_duplicate_frame_optional(
    frames: &mut Vec<Option<Frame>>,
    animations: &mut [Option<Animation>],
    source: usize,
    after: usize,
) -> Result<usize, String> {
    let source_frame = frames
        .get(source)
        .and_then(|f| f.as_ref())
        .ok_or_else(|| format!("Source frame {} does not exist", source))?
        .clone();
    if frames.get(after).and_then(|f| f.as_ref()).is_none() {
        return Err(format!("Target frame {} does not exist", after));
    }

    let insert_at = after + 1;
    frames.insert(insert_at, Some(source_frame));
    shift_optional_refs_up(animations, insert_at);
    Ok(insert_at)
}

pub fn delete_frame_optional(
    frames: &mut Vec<Option<Frame>>,
    animations: &[Option<Animation>],
    index: usize,
) -> Result<(), String> {
    if index >= frames.len() {
        return Err(format!("Frame index {} out of range", index));
    }
    if optional_frame_referenced(animations, index as i32) {
        return Err(format!("Frame {} is referenced by a keyframe", index));
    }

    frames[index] = None;
    loop {
        let Some(last) = frames.last() else {
            break;
        };
        if last.is_some() {
            break;
        }
        let last_index = frames.len() - 1;
        if optional_frame_referenced(animations, last_index as i32) {
            break;
        }
        frames.pop();
    }
    Ok(())
}

pub fn insert_duplicate_frame_contiguous(
    frames: &mut Vec<Frame>,
    animations: &mut [Animation],
    source: usize,
    after: usize,
) -> Result<usize, String> {
    if source >= frames.len() {
        return Err(format!("Source frame {} out of range", source));
    }
    if after >= frames.len() {
        return Err(format!("Target frame {} out of range", after));
    }

    let copy = frames[source].clone();
    let insert_at = after + 1;
    frames.insert(insert_at, copy);
    for animation in animations.iter_mut() {
        for keyframe in &mut animation.key_frames {
            if keyframe.frame_ref >= insert_at as i32 {
                keyframe.frame_ref += 1;
            }
        }
    }
    Ok(insert_at)
}

pub fn delete_frame_contiguous(
    frames: &mut Vec<Frame>,
    animations: &mut [Animation],
    index: usize,
) -> Result<(), String> {
    if index >= frames.len() {
        return Err(format!("Frame index {} out of range", index));
    }
    if contiguous_frame_referenced(animations, index as i32) {
        return Err(format!("Frame {} is referenced by a keyframe", index));
    }

    frames.remove(index);
    for animation in animations.iter_mut() {
        for keyframe in &mut animation.key_frames {
            if keyframe.frame_ref > index as i32 {
                keyframe.frame_ref -= 1;
            }
        }
    }
    Ok(())
}

pub fn replace_keyframe_frame(anim: &mut Animation, keyframe: usize, frame_ref: i32) -> bool {
    if let Some(kf) = anim.key_frames.get_mut(keyframe) {
        kf.frame_ref = frame_ref;
        true
    } else {
        false
    }
}

pub fn move_keyframe(anim: &mut Animation, from: usize, to: usize) -> bool {
    let len = anim.key_frames.len();
    if from >= len || to >= len {
        return false;
    }
    if from == to {
        return true;
    }
    let keyframe = anim.key_frames.remove(from);
    anim.key_frames.insert(to, keyframe);
    true
}

pub fn duplicate_keyframe(anim: &mut Animation, index: usize) -> Option<usize> {
    if index >= anim.key_frames.len() {
        return None;
    }
    let copy = anim.key_frames[index].clone();
    let inserted = index + 1;
    anim.key_frames.insert(inserted, copy);
    Some(inserted)
}

/// Labels for actor part indices (2000 + frame index) in the part picker.
pub fn actor_frame_entries<'a>(
    animations: impl IntoIterator<Item = &'a Animation>,
    frames: impl IntoIterator<Item = (usize, usize)>,
) -> Vec<(i32, String)> {
    let animations: Vec<&Animation> = animations.into_iter().collect();
    frames
        .into_iter()
        .map(|(index, parts)| {
            let mut used_by: Vec<&str> = Vec::new();
            for animation in &animations {
                if animation
                    .key_frames
                    .iter()
                    .any(|key| key.frame_ref == index as i32)
                    && !used_by.contains(&animation.name.as_str())
                {
                    used_by.push(animation.name.as_str());
                }
            }
            let mut label = format!(
                "actor {}  frame {}  {} part{}",
                2000 + index as i32,
                index,
                parts,
                if parts == 1 { "" } else { "s" }
            );
            if !used_by.is_empty() {
                let shown: Vec<&str> = used_by.iter().take(3).copied().collect();
                label.push_str(&format!("  used by {}", shown.join(", ")));
                if used_by.len() > 3 {
                    label.push_str(&format!(" +{}", used_by.len() - 3));
                }
            }
            (2000 + index as i32, label)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::char_def::KeyFrame;

    fn part(idx: i32, location: (f32, f32), rotation: f32) -> Part {
        Part {
            idx,
            location,
            rotation,
            scaling: (1.0, 1.0),
            flip: 0,
            parent: -1,
            parent_loc_offset: (0.0, 0.0),
            parent_rotation_offset: 0.0,
        }
    }

    fn frame(parts: Vec<Part>) -> Frame {
        Frame { parts }
    }

    fn keyframe(frame_ref: i32, duration: i32) -> KeyFrame {
        KeyFrame {
            frame_ref,
            duration,
            lerp: false,
            scripts: Vec::new(),
        }
    }

    fn animation(name: &str, refs: &[i32]) -> Animation {
        Animation {
            name: name.to_string(),
            key_frames: refs
                .iter()
                .enumerate()
                .map(|(i, &r)| keyframe(r, (i + 1) as i32))
                .collect(),
        }
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {}, got {}",
            expected,
            actual
        );
    }

    fn assert_angle_close(actual: f32, expected: f32) {
        assert!(
            shortest_angle_delta(expected, actual).abs() < 1e-4,
            "expected angle {}, got {}",
            expected,
            actual
        );
    }

    #[test]
    fn can_parent_rejects_invalid_and_cycles() {
        let root = part(0, (0.0, 0.0), 0.0);
        let mut child = part(1, (1.0, 0.0), 0.0);
        child.parent = 0;
        let mut grandchild = part(2, (2.0, 0.0), 0.0);
        grandchild.parent = 1;
        let mut f2 = frame(vec![root, child, grandchild]);

        assert!(!can_parent(&f2, 1, 1));
        assert!(!can_parent(&f2, 0, 2));
        assert!(!can_parent(&f2, 1, 2));
        assert!(!can_parent(&f2, 99, 0));
        assert!(!can_parent(&f2, 0, 99));
        assert!(can_parent(&f2, 2, 0));

        assert!(set_parent(&mut f2, 0, Some(2)).is_err());
        assert_eq!(f2.parts[0].parent, -1);
        assert!(set_parent(&mut f2, 9, Some(0)).is_err());
        assert!(set_parent(&mut f2, 0, Some(9)).is_err());
    }

    #[test]
    fn set_parent_preserves_world_transform_and_clear_bakes() {
        let mut parent = part(0, (10.0, 20.0), 0.5);
        parent.scaling = (1.0, 1.0);
        let mut child = part(1, (13.0, 24.0), 0.8);
        child.scaling = (1.5, 1.5);
        let mut f = frame(vec![parent, child]);

        set_parent(&mut f, 1, Some(0)).unwrap();
        assert_eq!(f.parts[1].parent, 0);
        let expected_local = {
            let (s, c) = (0.5f32.sin(), 0.5f32.cos());
            let dx = 3.0;
            let dy = 4.0;
            (c * dx + s * dy, -s * dx + c * dy)
        };
        assert_close(f.parts[1].parent_loc_offset.0, expected_local.0);
        assert_close(f.parts[1].parent_loc_offset.1, expected_local.1);
        assert_close(f.parts[1].parent_rotation_offset, 0.3);
        let resolved = resolved_transforms(&f);
        assert_close(resolved[1].0, 13.0);
        assert_close(resolved[1].1, 24.0);
        assert_close(resolved[1].2, 0.8);

        // Move the parent and refresh children, then clear the parent link.
        f.parts[0].location = (30.0, -5.0);
        f.parts[0].rotation = 1.2;
        update_children(&mut f, 0);
        let world_before_clear = resolved_transforms(&f)[1];
        set_parent(&mut f, 1, None).unwrap();
        assert_eq!(f.parts[1].parent, -1);
        assert_eq!(f.parts[1].parent_loc_offset, (0.0, 0.0));
        assert_close(f.parts[1].parent_rotation_offset, 0.0);
        assert_close(f.parts[1].location.0, world_before_clear.0);
        assert_close(f.parts[1].location.1, world_before_clear.1);
        assert_angle_close(f.parts[1].rotation, world_before_clear.2);
        let resolved_after = resolved_transforms(&f);
        assert_close(resolved_after[1].0, world_before_clear.0);
        assert_close(resolved_after[1].1, world_before_clear.1);
        assert_angle_close(resolved_after[1].2, world_before_clear.2);
    }

    #[test]
    fn move_and_rotate_child_update_offsets_and_children() {
        let root = part(0, (10.0, 0.0), PI / 2.0);
        let mut child = part(1, (10.0, 2.0), PI / 2.0);
        child.parent = 0;
        child.parent_loc_offset = (2.0, 0.0);
        let mut grandchild = part(2, (10.0, 3.0), PI / 2.0);
        grandchild.parent = 1;
        grandchild.parent_loc_offset = (1.0, 0.0);
        let mut f = frame(vec![root, child, grandchild]);

        move_part(&mut f, 1, 3.0, -1.0).unwrap();
        assert_close(f.parts[1].parent_loc_offset.0, 1.0);
        assert_close(f.parts[1].parent_loc_offset.1, -3.0);
        let resolved = resolved_transforms(&f);
        assert_close(resolved[1].0, 13.0);
        assert_close(resolved[1].1, 1.0);
        assert_close(f.parts[1].location.0, 13.0);
        assert_close(f.parts[1].location.1, 1.0);
        assert_close(resolved[2].0, 13.0);
        assert_close(resolved[2].1, 2.0);

        rotate_part(&mut f, 1, 0.25).unwrap();
        assert_close(f.parts[1].parent_rotation_offset, 0.25);
        let resolved = resolved_transforms(&f);
        assert_close(resolved[1].2, PI / 2.0 + 0.25);
        assert_angle_close(resolved[2].2, PI / 2.0 + 0.25);
        let child_world = resolved[1];
        let expected = apply_parent_transform(child_world, (1.0, 0.0), 0.0);
        assert_close(resolved[2].0, expected.0);
        assert_close(resolved[2].1, expected.1);

        scale_part(&mut f, 1, 2.0, 0.5).unwrap();
        assert_eq!(f.parts[1].scaling, (2.0, 0.5));
        assert!(move_part(&mut f, 9, 1.0, 1.0).is_err());
    }

    #[test]
    fn swap_and_remove_remap_parent_indices() {
        let mut p0 = part(0, (0.0, 0.0), 0.0);
        p0.idx = 10;
        let mut p1 = part(1, (1.0, 0.0), 0.0);
        p1.idx = 11;
        p1.parent = 0;
        p1.parent_loc_offset = (1.0, 0.0);
        let mut p2 = part(2, (2.0, 0.0), 0.0);
        p2.idx = 12;
        p2.parent = 1;
        p2.parent_loc_offset = (1.0, 0.0);
        let mut f = frame(vec![p0, p1, p2]);

        swap_parts(&mut f, 0, 2).unwrap();
        assert_eq!(f.parts[0].idx, 12);
        assert_eq!(f.parts[1].idx, 11);
        assert_eq!(f.parts[2].idx, 10);
        assert_eq!(f.parts[0].parent, 1);
        assert_eq!(f.parts[1].parent, 2);
        assert_eq!(f.parts[2].parent, -1);
        assert!(swap_parts(&mut f, 0, 9).is_err());

        // Old chain 2 -> 1 -> 0, built fresh for removal.
        let mut a = part(0, (0.0, 0.0), 0.0);
        a.location = (0.0, 0.0);
        let mut b = part(1, (5.0, 0.0), 0.0);
        b.parent = 0;
        b.parent_loc_offset = (5.0, 0.0);
        let mut c = part(2, (7.0, 1.0), 0.3);
        c.parent = 1;
        c.parent_loc_offset = (2.0, 1.0);
        c.parent_rotation_offset = 0.3;
        let mut d = part(3, (4.0, 0.0), 0.0);
        d.parent = 0;
        d.parent_loc_offset = (4.0, 0.0);
        let mut e = part(4, (6.0, 0.0), 0.0);
        e.parent = 3;
        e.parent_loc_offset = (2.0, 0.0);
        let mut f2 = frame(vec![a, b, c, d, e]);
        remove_part(&mut f2, 1).unwrap();
        assert_eq!(f2.parts.len(), 4);
        assert_eq!(f2.parts[0].parent, -1);
        // Old c is orphaned, world transform baked.
        assert_eq!(f2.parts[1].parent, -1);
        assert_eq!(f2.parts[1].parent_loc_offset, (0.0, 0.0));
        assert_close(f2.parts[1].location.0, 7.0);
        assert_close(f2.parts[1].location.1, 1.0);
        assert_close(f2.parts[1].rotation, 0.3);
        // Old d stays on root, old e parent 3 remapped to 2.
        assert_eq!(f2.parts[2].parent, 0);
        assert_eq!(f2.parts[3].parent, 2);
        assert!(remove_part(&mut f2, 9).is_err());
    }

    #[test]
    fn duplicate_part_respects_limit_and_inserts_after_source() {
        let mut f = frame(vec![part(0, (0.0, 0.0), 0.0), part(1, (1.0, 0.0), 0.0)]);
        assert_eq!(duplicate_part(&mut f, 0), Some(1));
        assert_eq!(f.parts.len(), 3);
        assert_eq!(f.parts[1].location, (0.0, 0.0));
        assert_eq!(f.parts[2].location, (1.0, 0.0));
        assert_eq!(duplicate_part(&mut f, 9), None);

        while f.parts.len() < MAX_PARTS {
            f.parts.push(part(0, (0.0, 0.0), 0.0));
        }
        assert_eq!(duplicate_part(&mut f, 0), None);
    }

    #[test]
    fn neighbor_copy_and_lerp_handle_rotation_and_mismatches() {
        let mut source_part = part(5, (1.0, 2.0), 0.5);
        source_part.scaling = (2.0, 3.0);
        source_part.flip = 0;
        let mut source_child = part(6, (5.0, 2.0), 0.5);
        source_child.parent = 0;
        source_child.parent_loc_offset = (4.0, 0.0);
        let source = frame(vec![source_part, source_child]);

        let mut target_part = part(5, (9.0, 9.0), 1.2);
        target_part.scaling = (1.0, 1.0);
        let mut target_child = part(6, (9.0, 9.0), 1.2);
        target_child.parent = 0;
        target_child.parent_loc_offset = (1.0, 0.0);
        let mut target = frame(vec![target_part, target_child]);

        assert!(copy_part_transform(&mut target, &source, 0));
        assert_eq!(target.parts[0].location, (1.0, 2.0));
        assert_eq!(target.parts[0].scaling, (2.0, 3.0));
        assert_close(target.parts[0].rotation, 0.5);
        assert_eq!(target.parts[0].parent_loc_offset, (0.0, 0.0));
        assert_eq!(target.parts[1].parent, 0);
        assert_eq!(target.parts[1].parent_loc_offset, (1.0, 0.0));
        let expected_child = apply_parent_transform((1.0, 2.0, 0.5), (1.0, 0.0), 0.0);
        assert_close(target.parts[1].location.0, expected_child.0);
        assert_close(target.parts[1].location.1, expected_child.1);
        assert_angle_close(target.parts[1].rotation, expected_child.2);

        let mut mismatched = duplicate_frame(&target);
        mismatched.parts[0].idx = 99;
        let before = mismatched.parts[0].location;
        assert!(!copy_part_transform(&mut mismatched, &source, 0));
        assert_eq!(mismatched.parts[0].location, before);
        let mut wrong_flip = duplicate_frame(&target);
        wrong_flip.parts[0].flip = 1;
        assert!(!copy_part_transform(&mut wrong_flip, &source, 0));
        assert!(!copy_part_transform(&mut target, &source, 9));

        let mut prev_part = part(2, (0.0, 0.0), 3.0);
        prev_part.scaling = (2.0, 4.0);
        let mut cur_part = part(2, (10.0, 0.0), -3.1);
        cur_part.scaling = (4.0, 2.0);
        let mut next_part = part(2, (20.0, 0.0), 3.0);
        next_part.scaling = (6.0, 3.0);
        let prev = frame(vec![prev_part]);
        let mut cur = frame(vec![cur_part]);
        let next = frame(vec![next_part]);

        assert!(lerp_part_with_neighbors(&prev, &mut cur, &next, 0));
        assert_close(cur.parts[0].location.0, 10.0);
        assert_close(cur.parts[0].location.1, 0.0);
        assert_close(cur.parts[0].scaling.0, 4.0);
        assert_close(cur.parts[0].scaling.1, 3.0);
        // Circular average of 3.0, -3.1 (3.183) and 3.0 is about 3.061.
        let expected_rotation = normalize_angle(-3.1 + 2.0 * normalize_angle(3.0 - (-3.1)) / 3.0);
        assert_angle_close(cur.parts[0].rotation, expected_rotation);

        let mut mismatch_cur = frame(vec![part(3, (10.0, 0.0), 0.0)]);
        let before = mismatch_cur.parts[0].location;
        assert!(!lerp_part_with_neighbors(
            &prev,
            &mut mismatch_cur,
            &next,
            0
        ));
        assert_eq!(mismatch_cur.parts[0].location, before);

        // Parent offsets average only when all three share the same parent.
        let mut pp = part(5, (0.0, 0.0), 0.2);
        pp.parent = 0;
        pp.parent_loc_offset = (2.0, 0.0);
        let mut pc = part(5, (1.0, 0.0), 0.4);
        pc.parent = 0;
        pc.parent_loc_offset = (4.0, 2.0);
        let mut pn = part(5, (2.0, 0.0), 0.6);
        pn.parent = 0;
        pn.parent_loc_offset = (6.0, 4.0);
        let pf = frame(vec![part(0, (0.0, 0.0), 0.0), pp]);
        let cf = frame(vec![part(0, (0.0, 0.0), 0.0), pc.clone()]);
        let nf = frame(vec![part(0, (0.0, 0.0), 0.0), pn]);
        let mut cf = cf;
        assert!(lerp_part_with_neighbors(&pf, &mut cf, &nf, 1));
        assert_close(cf.parts[1].parent_loc_offset.0, 4.0);
        assert_close(cf.parts[1].parent_loc_offset.1, 2.0);
        assert_close(cf.parts[1].parent_rotation_offset, 0.0);
        let mut nf_other = nf.clone();
        nf_other.parts[1].parent = -1;
        nf_other.parts[1].parent_loc_offset = (100.0, 100.0);
        let mut cf2 = frame(vec![part(0, (0.0, 0.0), 0.0), pc.clone()]);
        let before_offset = cf2.parts[1].parent_loc_offset;
        assert!(lerp_part_with_neighbors(&pf, &mut cf2, &nf_other, 1));
        assert_eq!(cf2.parts[1].parent_loc_offset, before_offset);
    }

    #[test]
    fn frame_usage_counts_valid_references() {
        let mut anim2 = animation("second", &[2, -1, 99]);
        anim2.key_frames[0].duration = 7;
        let optional = vec![Some(animation("first", &[0, 2, 3])), None, Some(anim2)];
        assert_eq!(frame_usage_optional(&optional, 5), vec![1, 0, 2, 1, 0]);

        let contiguous = vec![animation("first", &[0, 2, 3]), animation("second", &[2])];
        assert_eq!(frame_usage_contiguous(&contiguous, 5), vec![1, 0, 2, 1, 0]);
    }

    #[test]
    fn optional_frame_insert_delete_and_reference_remapping() {
        let marker = |x: f32| frame(vec![part(0, (x, 0.0), 0.0)]);
        let mut frames = vec![
            Some(marker(0.0)),
            Some(marker(1.0)),
            Some(marker(2.0)),
            Some(marker(3.0)),
        ];
        let mut animations = vec![Some(animation("a", &[0, 2, 3])), None];

        let inserted = insert_duplicate_frame_optional(&mut frames, &mut animations, 1, 1).unwrap();
        assert_eq!(inserted, 2);
        assert_eq!(frames.len(), 5);
        assert_eq!(frames[2].as_ref().unwrap().parts[0].location.0, 1.0);
        assert_eq!(
            animations[0]
                .as_ref()
                .unwrap()
                .key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            vec![0, 3, 4]
        );
        assert!(insert_duplicate_frame_optional(&mut frames, &mut animations, 99, 0).is_err());

        let mut opt_frames = vec![Some(marker(0.0)), Some(marker(1.0)), Some(marker(2.0))];
        let blocked_anims = vec![Some(animation("a", &[0, 2]))];
        assert!(delete_frame_optional(&mut opt_frames, &blocked_anims, 2).is_err());
        assert!(opt_frames[2].is_some());
        assert_eq!(
            blocked_anims[0].as_ref().unwrap().key_frames[1].frame_ref,
            2
        );

        // Unreferenced middle slot becomes None, indices stay.
        assert!(delete_frame_optional(&mut opt_frames, &blocked_anims, 1).is_ok());
        assert_eq!(opt_frames.len(), 3);
        assert!(opt_frames[1].is_none());

        // Trailing referenced None blocks trimming.
        opt_frames[2] = None;
        assert!(delete_frame_optional(&mut opt_frames, &blocked_anims, 1).is_ok());
        assert_eq!(opt_frames.len(), 3);
        assert!(opt_frames[1].is_none());
        assert!(opt_frames[2].is_none());

        // Unreferenced trailing None frames are trimmed.
        let unused = vec![Some(animation("a", &[0]))];
        assert!(delete_frame_optional(&mut opt_frames, &unused, 1).is_ok());
        assert_eq!(opt_frames.len(), 1);
        assert!(opt_frames[0].is_some());
        assert!(delete_frame_optional(&mut opt_frames, &unused, 9).is_err());

        animations[0].as_mut().unwrap().key_frames[0].frame_ref = 0;
    }

    #[test]
    fn contiguous_frame_insert_delete_and_reference_remapping() {
        let marker = |x: f32| frame(vec![part(0, (x, 0.0), 0.0)]);
        let mut frames = vec![marker(0.0), marker(1.0), marker(2.0), marker(3.0)];
        let mut animations = vec![animation("a", &[0, 2, 3])];

        let inserted =
            insert_duplicate_frame_contiguous(&mut frames, &mut animations, 0, 0).unwrap();
        assert_eq!(inserted, 1);
        assert_eq!(frames.len(), 5);
        assert_eq!(frames[1].parts[0].location.0, 0.0);
        assert_eq!(frames[2].parts[0].location.0, 1.0);
        assert_eq!(
            animations[0]
                .key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            vec![0, 3, 4]
        );

        assert!(delete_frame_contiguous(&mut frames, &mut animations, 0).is_err());
        assert_eq!(frames.len(), 5);
        assert_eq!(
            animations[0]
                .key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            vec![0, 3, 4]
        );

        // Index 1 is the inserted duplicate, unreferenced: remove and decrement refs above it.
        assert!(delete_frame_contiguous(&mut frames, &mut animations, 1).is_ok());
        assert_eq!(frames.len(), 4);
        assert_eq!(frames[1].parts[0].location.0, 1.0);
        assert_eq!(
            animations[0]
                .key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            vec![0, 2, 3]
        );
        assert!(insert_duplicate_frame_contiguous(&mut frames, &mut animations, 9, 0).is_err());
        assert!(delete_frame_contiguous(&mut frames, &mut animations, 9).is_err());
    }

    #[test]
    fn keyframe_duplicate_move_and_replace() {
        let mut anim = animation("a", &[0, 1, 2, 3]);
        anim.key_frames[1].scripts.push("print".to_string());

        assert_eq!(duplicate_keyframe(&mut anim, 1), Some(2));
        assert_eq!(anim.key_frames.len(), 5);
        assert_eq!(
            anim.key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            vec![0, 1, 1, 2, 3]
        );
        assert_eq!(anim.key_frames[2].scripts, vec!["print".to_string()]);
        assert_eq!(duplicate_keyframe(&mut anim, 9), None);

        let mut move_anim = animation("b", &[0, 1, 2, 3]);
        assert!(move_keyframe(&mut move_anim, 0, 2));
        assert_eq!(
            move_anim
                .key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            vec![1, 2, 0, 3]
        );
        assert!(move_keyframe(&mut move_anim, 3, 1));
        assert_eq!(
            move_anim
                .key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            vec![1, 3, 2, 0]
        );
        assert!(move_keyframe(&mut move_anim, 2, 2));
        let before = move_anim
            .key_frames
            .iter()
            .map(|k| k.frame_ref)
            .collect::<Vec<_>>();
        assert!(!move_keyframe(&mut move_anim, 0, 9));
        assert!(!move_keyframe(&mut move_anim, 9, 0));
        assert_eq!(
            move_anim
                .key_frames
                .iter()
                .map(|k| k.frame_ref)
                .collect::<Vec<_>>(),
            before
        );

        assert!(replace_keyframe_frame(&mut move_anim, 2, 7));
        assert_eq!(move_anim.key_frames[2].frame_ref, 7);
        assert!(!replace_keyframe_frame(&mut move_anim, 9, 7));
    }
    #[test]
    fn actor_frame_entries_label_indices_and_usage() {
        let animations = vec![
            Animation {
                name: "idle".to_string(),
                key_frames: vec![
                    KeyFrame {
                        frame_ref: 0,
                        duration: 4,
                        lerp: false,
                        scripts: Vec::new(),
                    },
                    KeyFrame {
                        frame_ref: 0,
                        duration: 4,
                        lerp: false,
                        scripts: Vec::new(),
                    },
                ],
            },
            Animation {
                name: "attack".to_string(),
                key_frames: vec![KeyFrame {
                    frame_ref: 1,
                    duration: 2,
                    lerp: false,
                    scripts: Vec::new(),
                }],
            },
            Animation {
                name: "cast".to_string(),
                key_frames: vec![KeyFrame {
                    frame_ref: 1,
                    duration: 2,
                    lerp: false,
                    scripts: Vec::new(),
                }],
            },
            Animation {
                name: "run".to_string(),
                key_frames: vec![KeyFrame {
                    frame_ref: 2,
                    duration: 2,
                    lerp: false,
                    scripts: Vec::new(),
                }],
            },
        ];
        let entries = actor_frame_entries(
            animations.iter(),
            vec![(0usize, 3usize), (1, 1), (2, 2), (5, 0)],
        );
        assert_eq!(
            entries.iter().map(|(value, _)| *value).collect::<Vec<_>>(),
            vec![2000, 2001, 2002, 2005]
        );
        assert!(entries[0].1.contains("actor 2000  frame 0  3 parts  used by idle"));
        assert_eq!(entries[0].1.matches("idle").count(), 1);
        assert!(entries[1].1.contains("1 part  used by attack, cast"));
        assert!(entries[2].1.ends_with("used by run"));
        assert!(!entries[3].1.contains("used by"));
    }

}
