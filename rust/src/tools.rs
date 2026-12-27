//! Stable tool IDs are stored in .gdpaint files. Append IDs, never renumber.
use godot::global::Key;

pub type ToolSizes = [f32; GRADIENT as usize + 1];
pub const DEFAULT_SIZES: ToolSizes = [24.; GRADIENT as usize + 1];

pub const GRADIENT: i32 = 22;
pub const BRUSH: i32 = 0;
pub const FILL: i32 = 1;
pub const PICKER: i32 = 2;
pub const LASSO: i32 = 3;
pub const BLUR: i32 = 4;
pub const SMEAR: i32 = 5;
pub const ERASER: i32 = 6;
// ID 7 is retired. Old projects reopen it as Brush.

// Tool ID, scene unique name, key, requires Shift.
pub const BUTTONS: &[(i32, &str, Key, bool)] = &[
    (BRUSH, "%Brush", Key::B, false),
    (FILL, "%Fill", Key::F, false),
    (PICKER, "%Picker", Key::I, false),
    (LASSO, "%Lasso", Key::D, false),
    (BLUR, "%Blur", Key::U, false),
    (SMEAR, "%Smear", Key::S, false),
    (ERASER, "%Eraser", Key::E, false),
];

pub fn shortcut(key: Key, shift: bool) -> Option<i32> {
    use crate::paint_canvas::selection::{FREE, RECT, WAND};
    match key {
        Key::M if shift => Some(RECT),
        Key::W => Some(WAND),
        Key::G if !shift => Some(GRADIENT),
        Key::L if shift => Some(FREE),
        _ => BUTTONS
            .iter()
            .find(|(_, _, k, s)| *k == key && *s == shift)
            .map(|entry| entry.0),
    }
}

pub fn valid(id: i32) -> bool {
    use crate::paint_canvas::{
        selection::{MAGNETIC, RECT},
        warp::{CCW, PUSH},
    };
    id == GRADIENT
        || BUTTONS.iter().any(|e| e.0 == id)
        || (RECT..=MAGNETIC).contains(&id)
        || (PUSH..=CCW).contains(&id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buttons_have_unique_shortcuts_and_ids() {
        assert_eq!(shortcut(Key::G, false), Some(GRADIENT));
        assert_eq!(shortcut(Key::G, true), None);
        for (i, &(id, node, key, shift)) in BUTTONS.iter().enumerate() {
            assert_eq!(shortcut(key, shift), Some(id));
            assert!(!BUTTONS[..i].iter().any(|e| e.0 == id || e.1 == node));
            assert!(valid(id));
        }
    }
}
