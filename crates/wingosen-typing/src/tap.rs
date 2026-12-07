//! Recognizes a tap of Ctrl+Shift on their own: both pressed, both released,
//! nothing else in between. Ctrl+Shift+T and the like stay shortcuts.

/// A held chord let go after this long was not meant as a switch.
pub const MAX_TAP_MS: u64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapKey {
    Ctrl,
    Shift,
    /// Any other key, or a mouse click.
    Other,
}

#[derive(Default, Debug)]
pub struct ModifierTap {
    ctrl: bool,
    shift: bool,
    /// Both were down at the same time since the first one went down.
    both: bool,
    /// Another key or a click came while a modifier was down.
    spoiled: bool,
    started_ms: u64,
}

impl ModifierTap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether Ctrl or Shift is held as far as this tracker knows.
    pub fn held(&self) -> bool {
        self.ctrl || self.shift
    }

    /// Forgets a chord in progress, e.g. when the keys go to another window
    /// and their releases will not be seen here.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn down(&mut self, key: TapKey, now_ms: u64) {
        match key {
            TapKey::Ctrl | TapKey::Shift => {
                if !self.held() {
                    self.both = false;
                    self.spoiled = false;
                    self.started_ms = now_ms;
                }
                if key == TapKey::Ctrl {
                    self.ctrl = true;
                } else {
                    self.shift = true;
                }
                if self.ctrl && self.shift {
                    self.both = true;
                }
            }
            TapKey::Other => {
                if self.held() {
                    self.spoiled = true;
                }
            }
        }
    }

    /// Returns true when this release completes a tap.
    pub fn up(&mut self, key: TapKey, now_ms: u64) -> bool {
        match key {
            TapKey::Ctrl => self.ctrl = false,
            TapKey::Shift => self.shift = false,
            TapKey::Other => return false,
        }
        if self.held() {
            return false;
        }
        let tap = self.both && !self.spoiled && now_ms.saturating_sub(self.started_ms) <= MAX_TAP_MS;
        self.both = false;
        self.spoiled = false;
        tap
    }
}

#[cfg(test)]
mod tests {
    use super::TapKey::{Ctrl, Other, Shift};
    use super::*;

    fn run(events: &[(&str, TapKey, u64)]) -> Vec<bool> {
        let mut t = ModifierTap::new();
        events
            .iter()
            .filter_map(|&(dir, key, ms)| {
                if dir == "down" {
                    t.down(key, ms);
                    None
                } else {
                    Some(t.up(key, ms))
                }
            })
            .collect()
    }

    #[test]
    fn ctrl_then_shift_released_in_either_order() {
        assert_eq!(run(&[("down", Ctrl, 0), ("down", Shift, 20), ("up", Shift, 80), ("up", Ctrl, 90)]), [false, true]);
        assert_eq!(run(&[("down", Shift, 0), ("down", Ctrl, 20), ("up", Shift, 80), ("up", Ctrl, 90)]), [false, true]);
    }

    #[test]
    fn a_third_key_makes_it_a_shortcut() {
        let events = [("down", Ctrl, 0), ("down", Shift, 10), ("down", Other, 30), ("up", Shift, 60), ("up", Ctrl, 70)];
        assert_eq!(run(&events), [false, false]);
    }

    #[test]
    fn one_modifier_alone_does_not_tap() {
        assert_eq!(run(&[("down", Shift, 0), ("up", Shift, 50)]), [false]);
        assert_eq!(run(&[("down", Ctrl, 0), ("up", Ctrl, 50)]), [false]);
    }

    #[test]
    fn modifiers_pressed_one_after_the_other_do_not_tap() {
        assert_eq!(run(&[("down", Ctrl, 0), ("up", Ctrl, 40), ("down", Shift, 60), ("up", Shift, 90)]), [false, false]);
    }

    #[test]
    fn held_too_long_does_not_tap() {
        let late = MAX_TAP_MS + 1;
        let events = [("down", Ctrl, 0), ("down", Shift, 10), ("up", Shift, late), ("up", Ctrl, late)];
        assert_eq!(run(&events), [false, false]);
    }

    #[test]
    fn key_repeat_while_held_still_taps() {
        let events = [
            ("down", Ctrl, 0),
            ("down", Ctrl, 30),
            ("down", Shift, 40),
            ("down", Shift, 70),
            ("up", Ctrl, 100),
            ("up", Shift, 110),
        ];
        assert_eq!(run(&events), [false, true]);
    }

    #[test]
    fn a_shortcut_does_not_spoil_the_next_tap() {
        let events = [
            ("down", Ctrl, 0),
            ("down", Shift, 10),
            ("down", Other, 20),
            ("up", Shift, 40),
            ("up", Ctrl, 50),
            ("down", Ctrl, 200),
            ("down", Shift, 210),
            ("up", Ctrl, 260),
            ("up", Shift, 270),
        ];
        assert_eq!(run(&events), [false, false, false, true]);
    }

    #[test]
    fn letters_typed_before_the_chord_do_not_spoil_it() {
        let events =
            [("down", Other, 0), ("down", Ctrl, 100), ("down", Shift, 110), ("up", Ctrl, 150), ("up", Shift, 160)];
        assert_eq!(run(&events), [false, true]);
    }

    #[test]
    fn reset_forgets_a_held_modifier() {
        let mut t = ModifierTap::new();
        t.down(Ctrl, 0);
        t.reset();
        // The Ctrl release went elsewhere; Shift alone must not tap now.
        t.down(Shift, 100);
        assert!(!t.up(Shift, 150));
    }
}
