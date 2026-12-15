//! Keeps track of the reading position, independent of drawing.

/// One line as it appears on screen, after wrapping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Index of the line's first character in the script.
    pub first_char: usize,
    pub top: f32,
    pub height: f32,
    pub blank: bool,
}

impl Line {
    fn center(&self) -> f32 {
        self.top + self.height / 2.0
    }
}

#[derive(Default)]
pub struct Scroller {
    lines: Vec<Line>,
    /// The point in the script that sits on the reading line.
    position: f32,
    /// Where a one-line step is heading.
    target: Option<f32>,
    /// The reading position as a character plus a fraction of its line, so
    /// the place is kept when zooming or resizing wraps the text differently.
    anchor: (usize, f32),
}

/// Distances below this are treated as "already there".
const CLOSE: f32 = 0.5;

impl Scroller {
    pub fn position(&self) -> f32 {
        self.position
    }

    pub fn is_stepping(&self) -> bool {
        self.target.is_some()
    }

    pub fn at_end(&self) -> bool {
        self.target.unwrap_or(self.position) >= self.end() - CLOSE
    }

    /// Fraction of the script already read, 0 to 1.
    pub fn progress(&self) -> f32 {
        let length = self.end() - self.start();
        if length > 0.0 {
            (self.position - self.start()) / length
        } else {
            0.0
        }
    }

    fn start(&self) -> f32 {
        self.lines.first().map_or(0.0, Line::center)
    }

    fn end(&self) -> f32 {
        self.lines.last().map_or(0.0, Line::center)
    }

    /// Forget the place; call when a new script is opened.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Use newly wrapped lines, staying at the same words.
    pub fn set_lines(&mut self, lines: Vec<Line>) {
        if lines == self.lines {
            return;
        }
        self.lines = lines;
        self.target = None;
        let (first_char, fraction) = self.anchor;
        let index = self
            .lines
            .partition_point(|l| l.first_char <= first_char)
            .saturating_sub(1);
        if let Some(line) = self.lines.get(index) {
            let position = line.center() + fraction * line.height;
            self.position = position.clamp(self.start(), self.end());
        }
    }

    fn move_to(&mut self, position: f32) {
        self.position = position.clamp(self.start(), self.end());
        let index = self
            .lines
            .partition_point(|l| l.top <= self.position)
            .saturating_sub(1);
        if let Some(line) = self.lines.get(index) {
            let fraction = (self.position - line.center()) / line.height;
            self.anchor = (line.first_char, fraction);
        }
    }

    /// Move freely, as with the mouse wheel.
    pub fn scroll_by(&mut self, distance: f32) {
        self.target = None;
        self.move_to(self.position + distance);
    }

    /// Glide to the next or previous line that has text on it.
    pub fn step(&mut self, forward: bool) {
        let from = self.target.unwrap_or(self.position);
        let centers = self.lines.iter().filter(|l| !l.blank).map(Line::center);
        self.target = if forward {
            centers.into_iter().find(|c| *c > from + CLOSE)
        } else {
            centers.rev().find(|c| *c < from - CLOSE)
        }
        .or(self.target);
    }

    pub fn jump_to_start(&mut self) {
        self.target = Some(self.start());
    }

    /// Advance time. `speed` is the auto-scroll speed, 0 when stopped.
    pub fn advance(&mut self, seconds: f32, speed: f32) {
        if let Some(target) = self.target {
            let remaining = target - self.position;
            let distance = remaining * (1.0 - (-16.0 * seconds).exp());
            if (remaining - distance).abs() < CLOSE {
                self.target = None;
                self.move_to(target);
            } else {
                self.move_to(self.position + distance);
            }
        } else if speed > 0.0 {
            self.move_to(self.position + speed * seconds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines 10 high; a line is blank where `chars` is 1 (just the newline).
    fn lines(chars: &[usize]) -> Vec<Line> {
        let mut first_char = 0;
        chars
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let line = Line {
                    first_char,
                    top: i as f32 * 10.0,
                    height: 10.0,
                    blank: n == 1,
                };
                first_char += n;
                line
            })
            .collect()
    }

    fn scroller(chars: &[usize]) -> Scroller {
        let mut s = Scroller::default();
        s.set_lines(lines(chars));
        s
    }

    fn settle(s: &mut Scroller) {
        for _ in 0..200 {
            s.advance(1.0 / 60.0, 0.0);
        }
    }

    #[test]
    fn step_moves_one_line_and_skips_blank_ones() {
        let mut s = scroller(&[20, 20, 1, 20]);
        assert_eq!(s.position(), 5.0);
        for expected in [15.0, 35.0, 35.0] {
            s.step(true);
            settle(&mut s);
            assert_eq!(s.position(), expected);
        }
        assert!(s.at_end());
        s.step(false);
        settle(&mut s);
        assert_eq!(s.position(), 15.0);
    }

    #[test]
    fn quick_steps_each_count() {
        let mut s = scroller(&[20; 10]);
        for _ in 0..3 {
            s.step(true);
        }
        settle(&mut s);
        assert_eq!(s.position(), 35.0);
    }

    #[test]
    fn auto_scroll_continues_after_a_step_and_stops_at_the_end() {
        let mut s = scroller(&[20; 10]);
        s.step(true);
        for _ in 0..60 {
            s.advance(1.0 / 60.0, 10.0);
        }
        assert!(s.position() > 16.0);
        for _ in 0..6000 {
            s.advance(1.0 / 60.0, 10.0);
        }
        assert_eq!(s.position(), 95.0);
        assert!(s.at_end());
    }

    #[test]
    fn place_is_kept_through_repeated_rewrapping() {
        let mut s = scroller(&[20; 10]);
        s.scroll_by(60.0); // Line 6, character 120.
        for _ in 0..20 {
            s.set_lines(lines(&[7; 30]));
            assert_eq!(s.position(), 175.0); // Character 120 is on line 17.
            s.set_lines(lines(&[20; 10]));
            assert_eq!(s.position(), 65.0);
        }
    }

    #[test]
    fn empty_script_is_safe() {
        let mut s = Scroller::default();
        s.step(true);
        s.scroll_by(10.0);
        s.advance(0.1, 10.0);
        assert_eq!(s.position(), 0.0);
        assert_eq!(s.progress(), 0.0);
    }
}
