//! Shapes, colors and the paths of the artwork. Colors are 0xRRGGBBAA, as in CSS. Each system draws them in its own way.

#[cfg_attr(windows, path = "draw/windows.rs")]
#[cfg_attr(unix, path = "draw/unix.rs")]
mod paint;

pub use paint::*;

pub type Stop = (f32, u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn touches(&self, other: &Rect) -> bool {
        self.x < other.x + other.w && other.x < self.x + self.w && self.y < other.y + other.h && other.y < self.y + self.h
    }

    /// Shrinks each side: left, top, right, bottom.
    pub fn inset(&self, l: f32, t: f32, r: f32, b: f32) -> Rect {
        rect(self.x + l, self.y + t, self.w - l - r, self.h - t - b)
    }
}

#[derive(Clone, Copy)]
pub enum Fill {
    Color(u32),
    /// Top to bottom, leaning right by this share of the width.
    Down(&'static [Stop], f32),
    Across(&'static [Stop]),
    /// Top to bottom, between two colors that can change.
    Blend(u32, u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// The kind of letters. A computer without the last two shows its usual ones.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Plain,
    /// Tall and narrow, for a large name.
    Narrow,
    /// All letters are equally wide, as on the display of a machine.
    Machine,
    /// Small pictures in color, which every system has among its letters.
    Picture,
}

type Point = (f32, f32);

#[derive(PartialEq, Debug)]
enum Step {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}

/// Reads the SVG path commands used by the artwork: M, L, H, V, Q, C and Z in either case.
fn parse_path(data: &str) -> Vec<Step> {
    // XAML prefixes its paths with a fill rule.
    let data = data.trim().trim_start_matches("F1");
    let mut steps = Vec::new();
    let (mut at, mut start): (Point, Point) = ((0.0, 0.0), (0.0, 0.0));
    let commands: Vec<usize> = data.char_indices().filter(|(_, c)| c.is_ascii_alphabetic()).map(|(i, _)| i).collect();
    for (n, &i) in commands.iter().enumerate() {
        let command = data.as_bytes()[i] as char;
        let numbers = parse_numbers(&data[i + 1..commands.get(n + 1).copied().unwrap_or(data.len())]);
        let relative = command.is_ascii_lowercase();
        let size = match command.to_ascii_uppercase() {
            'M' | 'L' => 2,
            'H' | 'V' => 1,
            'Q' => 4,
            'C' => 6,
            'Z' => {
                steps.push(Step::Close);
                at = start;
                continue;
            }
            other => panic!("unsupported path command {other}"),
        };
        for (n, group) in numbers.chunks_exact(size).enumerate() {
            let base = if relative { at } else { (0.0, 0.0) };
            let pair = |i: usize| (base.0 + group[i], base.1 + group[i + 1]);
            let (step, end) = match command.to_ascii_uppercase() {
                'M' if n == 0 => {
                    start = pair(0);
                    (Step::Move(start), start)
                }
                'M' | 'L' => (Step::Line(pair(0)), pair(0)),
                'H' => (Step::Line((base.0 + group[0], at.1)), (base.0 + group[0], at.1)),
                'V' => (Step::Line((at.0, base.1 + group[0])), (at.0, base.1 + group[0])),
                'Q' => (Step::Quad(pair(0), pair(2)), pair(2)),
                _ => (Step::Cubic(pair(0), pair(2), pair(4)), pair(4)),
            };
            steps.push(step);
            at = end;
        }
    }
    steps
}

/// Numbers can touch, as in `5-6` or `.5.5`.
fn parse_numbers(text: &str) -> Vec<f32> {
    let mut numbers = Vec::new();
    let mut word = String::new();
    for c in text.chars().chain([' ']) {
        let ends = c == ' ' || c == ',' || c == '-' || (c == '.' && word.contains('.'));
        if ends && !word.is_empty() {
            numbers.push(word.parse().expect("number in path"));
            word.clear();
        }
        if c != ' ' && c != ',' {
            word.push(c);
        }
    }
    numbers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_parse_like_svg() {
        let line = |x, y| Step::Line((x, y));
        assert_eq!(
            parse_path("M17 4v8H4.5M8 7l-5 5 5 5"),
            [Step::Move((17.0, 4.0)), line(17.0, 12.0), line(4.5, 12.0), Step::Move((8.0, 7.0)), line(3.0, 12.0), line(8.0, 17.0)]
        );
        assert_eq!(
            parse_path("F1M3 10h14m-6-6 6 6-6 6z"),
            [Step::Move((3.0, 10.0)), line(17.0, 10.0), Step::Move((11.0, 4.0)), line(17.0, 10.0), line(11.0, 16.0), Step::Close]
        );
        assert_eq!(parse_numbers(".5.25-1,2"), [0.5, 0.25, -1.0, 2.0]);
    }
}
