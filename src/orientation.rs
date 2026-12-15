//! Rotating and flipping the script.
//!
//! The script is laid out on an upright "page", then every point is rotated
//! clockwise and finally mirrored. Mirroring comes last, so "flip horizontal"
//! always swaps the screen's left and right, whatever the rotation is.

use eframe::egui::{Pos2, Rect, Vec2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Orientation {
    pub flip_h: bool,
    pub flip_v: bool,
    /// Clockwise quarter turns, 0 to 3.
    pub turns: u8,
}

impl Orientation {
    pub fn rotate(&mut self) {
        self.turns = (self.turns + 1) % 4;
    }

    pub fn is_sideways(self) -> bool {
        self.turns % 2 == 1
    }

    /// Size of the upright page that exactly fills `screen` once turned.
    pub fn page_size(self, screen: Rect) -> Vec2 {
        if self.is_sideways() {
            screen.size().yx()
        } else {
            screen.size()
        }
    }

    /// Where a point on the page (origin at its top left) lands on screen.
    pub fn to_screen(self, screen: Rect, point: Pos2) -> Pos2 {
        let v = point.to_vec2() - self.page_size(screen) / 2.0;
        let mut v = match self.turns % 4 {
            0 => v,
            1 => vec2(-v.y, v.x),
            2 => -v,
            _ => vec2(v.y, -v.x),
        };
        if self.flip_h {
            v.x = -v.x;
        }
        if self.flip_v {
            v.y = -v.y;
        }
        screen.center() + v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    const SCREEN: Rect = Rect {
        min: pos2(0.0, 0.0),
        max: pos2(200.0, 100.0),
    };

    fn top_left(turns: u8, flip_h: bool, flip_v: bool) -> Pos2 {
        let o = Orientation {
            flip_h,
            flip_v,
            turns,
        };
        o.to_screen(SCREEN, Pos2::ZERO)
    }

    #[test]
    fn rotations_are_clockwise() {
        assert_eq!(top_left(0, false, false), pos2(0.0, 0.0));
        assert_eq!(top_left(1, false, false), pos2(200.0, 0.0));
        assert_eq!(top_left(2, false, false), pos2(200.0, 100.0));
        assert_eq!(top_left(3, false, false), pos2(0.0, 100.0));
    }

    #[test]
    fn flips_follow_the_screen_at_every_rotation() {
        for turns in 0..4 {
            let p = top_left(turns, false, false);
            assert_eq!(top_left(turns, true, false), pos2(200.0 - p.x, p.y));
            assert_eq!(top_left(turns, false, true), pos2(p.x, 100.0 - p.y));
        }
    }

    #[test]
    fn page_always_fills_the_screen() {
        for turns in 0..4 {
            for (flip_h, flip_v) in [(false, false), (true, false), (false, true), (true, true)] {
                let o = Orientation {
                    flip_h,
                    flip_v,
                    turns,
                };
                let a = o.to_screen(SCREEN, Pos2::ZERO);
                let b = o.to_screen(SCREEN, o.page_size(SCREEN).to_pos2());
                assert_eq!(Rect::from_two_pos(a, b), SCREEN);
            }
        }
    }
}
