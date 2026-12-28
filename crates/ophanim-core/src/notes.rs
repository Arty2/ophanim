//! Notes: squares of paper as sticky ones are, to write on what's drawn.
//!
//! One is as large as a real one at every scale. It may be on an object, and then goes where
//! that goes.

use crate::drawing::{Drawing, ObjectId, Rgb, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::outline::{hull, is_in};

/// How wide and high one is, millimetres of the real world.
pub const SIDE: f64 = 76.0;
/// Its color (Carbon Yellow 30), and that of what's written on it.
pub const PAPER: Rgb = Rgb([0xf1, 0xc2, 0x1b]);
pub const INK: Rgb = Rgb([0, 0, 0]);
/// The longest text on one, characters.
pub const LONGEST: usize = 1000;

/// Left free around the text, of its side.
const MARGIN: f64 = 5.0 / 76.0;
/// How large its letters are at most, of its side, how much smaller they're tried each time,
/// and how small they are at least.
const LARGEST: f64 = 15.0 / 76.0;
const SMALLER: f64 = 0.9;
const SMALLEST: f64 = 2.0 / 76.0;
/// Rather than breaking a word they become as small as this.
const UNBROKEN: f64 = 6.0 / 76.0;
/// How wide a letter is and how far apart lines are, of the letters' size.
const WIDE: f64 = 0.6;
const HIGH: f64 = 1.2;

/// How long one's side is now, millimetres of the drawing: that follows the view's scale, and
/// so isn't part of what's drawn.
#[derive(Debug, Clone, Copy)]
pub struct Side(pub f64);

impl Default for Side {
    fn default() -> Self {
        Self(SIDE)
    }
}

/// Two drawings are the same whatever scale they're seen at.
impl PartialEq for Side {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// One of a drawing's notes.
#[derive(Debug, Clone, Copy)]
pub struct Note<'a> {
    pub id: ObjectId,
    pub text: &'a str,
    pub at: Pt,
    pub on: Option<ObjectId>,
}

/// All notes, the oldest first.
pub fn all(drawing: &Drawing) -> Vec<Note<'_>> {
    let notes = drawing.objects().iter().filter_map(|o| match &o.shape {
        Shape::Note { text, at, on, .. } => Some(Note {
            id: o.id,
            text,
            at: *at,
            on: *on,
        }),
        _ => None,
    });
    let mut notes: Vec<_> = notes.collect();
    notes.sort_by_key(|n| n.id);
    notes
}

/// What a note dropped at `p` is on: the frontmost thing there, all of it and not only its
/// lines.
pub fn under(drawing: &Drawing, p: Pt) -> Option<ObjectId> {
    let spot = Bounds::of(p, p);
    let is_there = |shape: &Shape| {
        if !shape.bounds().meets(&spot, 0.0) {
            return false;
        }
        match shape {
            Shape::Note { .. } | Shape::Measure { .. } => false,
            Shape::Line { .. } | Shape::Stroke { .. } => shape.distance(p) <= shape_reach(shape),
            _ => is_in(&hull(&shape.lines().concat()), p),
        }
    };
    let mut objects = drawing.objects().iter().rev();
    objects.find(|o| is_there(&o.shape)).map(|o| o.id)
}

/// How near a line one still is on it: a part of how long it is.
fn shape_reach(shape: &Shape) -> f64 {
    const PART: f64 = 0.05;
    let b = shape.bounds();
    b.width().max(b.height()) * PART
}

/// A note's text in lines, and how large its letters are, of the note's side: as large as fits.
/// Every letter is as wide as the others.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub size: f64,
    pub lines: Vec<String>,
}

impl Written {
    pub fn of(text: &str) -> Self {
        let room = 1.0 - 2.0 * MARGIN;
        let sizes = std::iter::successors(Some(LARGEST), |size| Some(size * SMALLER));
        let mut last = Self {
            size: SMALLEST,
            lines: Vec::new(),
        };
        for breaks in [false, true] {
            let least = if breaks { SMALLEST } else { UNBROKEN };
            for size in sizes.clone().take_while(|size| *size >= least) {
                let wide = (room / (size * WIDE) + 1e-9) as usize;
                let high = (room / (size * HIGH) + 1e-9) as usize;
                let Some(mut lines) = wrapped(text, wide, breaks) else {
                    continue;
                };
                if lines.len() <= high {
                    return Self { size, lines };
                }
                lines.truncate(high);
                last = Self { size, lines };
            }
        }
        // Only many short lines are too many for the smallest letters: what's too much is in
        // the list.
        last
    }

    /// Where each line is on a note whose side is `side`: its top left from the note's, how
    /// wide it is and how high.
    pub fn places(&self, side: f64) -> impl Iterator<Item = (&str, Bounds)> {
        let (size, from) = (self.size * side, MARGIN * side);
        let lines = self.lines.iter().enumerate();
        lines
            .filter(|(_, line)| !line.is_empty())
            .map(move |(i, line)| {
                let corner = pt(from, from + i as f64 * size * HIGH);
                let far = corner + pt(cells(line) as f64 * size * WIDE, size * HIGH);
                (line.as_str(), Bounds::of(corner, far))
            })
    }
}

/// How many letters wide a text is: those of some languages, and signs, take two.
fn cells(text: &str) -> usize {
    text.chars().map(cell).sum()
}

fn cell(c: char) -> usize {
    if (c as u32) < 0x1100 { 1 } else { 2 }
}

/// The text in lines no wider than `wide`; `None` if that would break a word and it mustn't.
fn wrapped(text: &str, wide: usize, breaks: bool) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let long = cells(word);
            let gap = usize::from(!line.is_empty());
            if cells(&line) + gap + long <= wide {
                line.extend(std::iter::repeat_n(' ', gap));
                line.push_str(word);
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if long <= wide {
                line.push_str(word);
                continue;
            }
            if !breaks {
                return None;
            }
            for c in word.chars() {
                if cells(&line) + cell(c) > wide {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
        }
        lines.push(line);
    }
    Some(lines)
}

/// What can be on a note: no more than fits, and nothing that can't be seen.
pub fn tidy(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let seen = text.chars().filter(|c| *c == '\n' || !c.is_control());
    seen.take(LONGEST).collect()
}

/// A table as a CSV file's text, as spreadsheets open it: with a mark that it's UTF-8.
pub fn csv(rows: &[Vec<String>]) -> String {
    let mut out = String::from('\u{feff}');
    for row in rows {
        let cells: Vec<_> = row.iter().map(|cell| quoted(cell)).collect();
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    }
    out
}

/// The rows of a table as [`csv`] writes it, or as a spreadsheet saves it again: with commas,
/// semicolons or tabs, and quotes only where they're needed.
pub fn from_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or_default();
    let mut is_quoted = false;
    let between = first.chars().find(|c| {
        is_quoted ^= *c == '"';
        !is_quoted && [',', ';', '\t'].contains(c)
    });
    let between = between.unwrap_or(',');
    let mut rows = Vec::new();
    let (mut row, mut cell) = (Vec::new(), String::new());
    let mut is_quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if is_quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' => is_quoted = !is_quoted,
            _ if is_quoted => cell.push(c),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c if c == between => row.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
    // The apostrophe that made a text of what looks like a formula.
    for cell in rows.iter_mut().flatten() {
        if let Some(rest) = cell.strip_prefix('\'')
            && rest.trim_start().starts_with(['=', '+', '-', '@'])
        {
            *cell = rest.to_owned();
        }
    }
    rows
}

/// A note that comes from a table.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// The one it was, if it has a number.
    pub id: Option<ObjectId>,
    pub text: String,
    pub at: Option<Pt>,
}

/// A cell in quotes. One that a spreadsheet would take for a formula begins with an
/// apostrophe, which makes it a text.
fn quoted(cell: &str) -> String {
    let is_number = cell.parse::<f64>().is_ok();
    let is_formula = !is_number && cell.trim_start().starts_with(['=', '+', '-', '@']);
    let mark = if is_formula { "'" } else { "" };
    format!("\"{mark}{}\"", cell.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_shrinks_to_fit_and_keeps_its_words_whole() {
        let short = Written::of("Paint this wall");
        assert_eq!(short.lines, ["Paint", "this", "wall"]);
        assert_eq!(short.size, LARGEST);
        let long = Written::of("Refrigerators go here");
        assert_eq!(long.lines, ["Refrigerators", "go here"]);
        assert!(long.size < short.size);
        // Lines are kept, empty ones too.
        assert_eq!(Written::of("a\n\nb").lines, ["a", "", "b"]);
        assert_eq!(Written::of("").lines, [""; 0]);
    }

    #[test]
    fn whatever_is_written_stays_on_the_note() {
        let texts = [
            "x".repeat(LONGEST),
            "word ".repeat(LONGEST / 5),
            "\n".repeat(LONGEST),
            "σημείωση ".repeat(100),
            "字".repeat(300),
        ];
        for text in texts {
            let written = Written::of(&text);
            for (line, at) in written.places(76.0) {
                assert!(at.min.x >= 5.0 - 1e-6 && at.max.x <= 71.0 + 1e-6, "{line}");
                assert!(at.min.y >= 5.0 - 1e-6 && at.max.y <= 71.0 + 1e-6, "{line}");
            }
        }
        // As much as may be written is there.
        let all: usize = Written::of(&"x".repeat(LONGEST))
            .lines
            .iter()
            .map(String::len)
            .sum();
        assert_eq!(all, LONGEST);
    }

    #[test]
    fn a_spreadsheet_runs_nothing() {
        let row = |cells: &[&str]| cells.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        let rows = [
            row(&["1", "Say \"hi\", twice\nover", "-120.5"]),
            row(&["2", "=1+1", " @SUM(A1)"]),
            row(&["3", "-x", "+30 210"]),
        ];
        assert_eq!(
            csv(&rows),
            "\u{feff}\"1\",\"Say \"\"hi\"\", twice\nover\",\"-120.5\"\r\n\
             \"2\",\"'=1+1\",\"' @SUM(A1)\"\r\n\
             \"3\",\"'-x\",\"'+30 210\"\r\n"
        );
    }

    #[test]
    fn a_table_is_read_back_as_it_was_written() {
        let rows = [
            ["1", "a \"b\", c\nd", "", "-5"],
            ["2", "=1+1", "Γάτα 3", "7' 10 1/2\""],
        ];
        let rows = rows.map(|row| row.map(str::to_owned).to_vec());
        assert_eq!(from_csv(&csv(&rows)), rows);
        // As spreadsheets of other countries save it.
        assert_eq!(from_csv("1;a, b;2,5\n\n"), [["1", "a, b", "2,5"]]);
        assert!(from_csv("").is_empty());
    }

    #[test]
    fn what_is_typed_is_tidied() {
        assert_eq!(tidy("a\r\nb\tc\u{7} "), "a\nbc ");
        assert_eq!(tidy(&"é".repeat(LONGEST + 5)).chars().count(), LONGEST);
    }
}
