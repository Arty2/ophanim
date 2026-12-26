//! Keys on the screen, to write without a keyboard: laid out as a phone's, with the numbers
//! above the letters, in English and Greek. Large enough to point at from afar.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::theme;

/// Keys in a row, and the parts of a key's place that are left free beside and under it.
const ACROSS: f32 = 10.0;
const GAP: f32 = 0.16;
const HIGH: f32 = 40.0;
const BETWEEN: f32 = 8.0;
const TEXT: f32 = 22.0;
const SMALL_TEXT: f32 = 15.0;
/// The line around the key the arrows are on.
const CHOSEN: f32 = 3.0;
/// Where the arrows start when the pointer is on no key: the middle row, at its middle.
const START: Spot = Spot { row: 2, x: 5.0 };

const NUMBERS: &str = "1234567890";
const ENGLISH: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
/// Each letter is where it is on an English keyboard, ς on W. The first, on Q, puts the accent
/// on the letter before.
const GREEK: [&str; 3] = ["΄ςερτυθιοπ", "ασδφγηξκλ", "ζχψωβνμ"];
const SYMBOLS: [&str; 3] = ["+×÷=/_<>[]", "!@#$%^&*()", "-'\":;,?"];
const TONOS: char = '΄';
const ACCENTED: [(char, char); 14] = [
    ('α', 'ά'),
    ('ε', 'έ'),
    ('η', 'ή'),
    ('ι', 'ί'),
    ('ο', 'ό'),
    ('υ', 'ύ'),
    ('ω', 'ώ'),
    ('Α', 'Ά'),
    ('Ε', 'Έ'),
    ('Η', 'Ή'),
    ('Ι', 'Ί'),
    ('Ο', 'Ό'),
    ('Υ', 'Ύ'),
    ('Ω', 'Ώ'),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Letter(char),
    /// The next letter is a capital.
    Shift,
    Symbols,
    Language,
    Space,
    Erase,
    Enter,
}

/// Which keys show, but for the language: that's a setting.
#[derive(Debug, Default)]
pub struct Keyboard {
    is_shifted: bool,
    has_symbols: bool,
    /// Where the remote's arrows are, until something points again.
    chosen: Option<Spot>,
    /// Where the pointer was on a key when they were last shown.
    pointed: Option<Spot>,
    /// What the remote's buttons asked for since then.
    asked: Vec<Ask>,
}

/// A place among the keys: a row, and how far from the left, in keys. The key there may be
/// another one once the letters change.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    row: usize,
    x: f32,
}

/// What the remote's buttons do on the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Left,
    Right,
    Up,
    Down,
    /// Presses the key the arrows are on.
    Press,
}

impl Keyboard {
    pub fn ask(&mut self, ask: Ask) {
        self.asked.push(ask);
    }

    /// The pointer is what chooses again.
    pub fn let_go(&mut self) {
        self.chosen = None;
        self.asked.clear();
    }

    /// Goes to the next key that way. Sideways it goes on at the other end of the row; up and
    /// down it keeps to its column, also past a wide key.
    fn step(&mut self, rows: &[Vec<Placed>], ask: Ask) {
        let Some(from) = self.chosen.or(self.pointed) else {
            self.chosen = Some(START);
            return;
        };
        let row = &rows[from.row];
        let along = |by: usize| {
            let (_, x, wide) = row[(nearest(row, from.x) + by) % row.len()];
            Spot {
                x: x + wide / 2.0,
                ..from
            }
        };
        let to_row = |row| Spot { row, ..from };
        self.chosen = Some(match ask {
            Ask::Left => along(row.len() - 1),
            Ask::Right => along(1),
            Ask::Up => to_row(from.row.saturating_sub(1)),
            Ask::Down => to_row((from.row + 1).min(rows.len() - 1)),
            Ask::Press => from,
        });
    }
}

/// Which key of a row is at `x`, or else the nearest one.
fn nearest(row: &[Placed], x: f32) -> usize {
    let far = |(_, from, wide): &Placed| (from - x).max(x - (from + wide)).max(0.0);
    let keys = row.iter().enumerate();
    let nearest = keys.min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)));
    nearest.map_or(0, |(i, _)| i)
}

/// What came of a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// The text is another now.
    Wrote,
    Language,
    Enter,
}

/// A key with its place: how far from the left and how wide, in keys.
type Placed = (Key, f32, f32);

fn rows(is_greek: bool, has_symbols: bool) -> [Vec<Placed>; 5] {
    let row = |letters: &str, from: f32| -> Vec<Placed> {
        let place = |(i, c)| (Key::Letter(c), from + i as f32, 1.0);
        letters.chars().enumerate().map(place).collect()
    };
    let [upper, middle, lower] = match (has_symbols, is_greek) {
        (true, _) => SYMBOLS,
        (false, true) => GREEK,
        (false, false) => ENGLISH,
    };
    let free = |letters: &str| ACROSS - letters.chars().count() as f32;
    let mut last = row(lower, 1.5);
    if !has_symbols {
        last.insert(0, (Key::Shift, 0.0, 1.35));
    }
    last.push((Key::Erase, 8.65, 1.35));
    [
        row(NUMBERS, 0.0),
        row(upper, 0.0),
        row(middle, free(middle) / 2.0),
        last,
        vec![
            (Key::Symbols, 0.0, 1.35),
            (Key::Language, 1.35, 1.0),
            (Key::Letter(','), 2.35, 1.0),
            (Key::Space, 3.35, 4.15),
            (Key::Letter('.'), 7.5, 1.0),
            (Key::Enter, 8.5, 1.5),
        ],
    ]
}

/// Shows the keys all across, and writes into `text`. `language` is the name of the one in use.
pub fn show(
    ui: &mut Ui,
    keys: &mut Keyboard,
    is_greek: bool,
    language: &str,
    text: &mut String,
) -> Option<Pressed> {
    let gap = ui.available_width() / ACROSS * GAP;
    // The last key has no gap after it.
    let one = (ui.available_width() + gap) / ACROSS;
    let mut pressed = None;
    for ask in std::mem::take(&mut keys.asked) {
        // Anew for each: the key before may have changed the letters.
        let rows = rows(is_greek, keys.has_symbols);
        match (ask, keys.chosen) {
            (Ask::Press, Some(at)) => {
                let row = &rows[at.row];
                pressed = press(row[nearest(row, at.x)].0, keys, text).or(pressed);
            }
            (Ask::Press, None) => {}
            _ => keys.step(&rows, ask),
        }
    }
    let rows = rows(is_greek, keys.has_symbols);
    let chosen = keys.chosen.map(|at| (at.row, nearest(&rows[at.row], at.x)));
    keys.pointed = None;
    let high = rows.len() as f32 * (HIGH + BETWEEN) - BETWEEN;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    for (y, row) in rows.iter().enumerate() {
        for (i, (key, x, wide)) in row.iter().enumerate() {
            let at = pos2(
                all.left() + x * one,
                all.top() + y as f32 * (HIGH + BETWEEN),
            );
            let rect = Rect::from_min_size(at, vec2(wide * one - gap, HIGH));
            let resp = ui.interact(
                rect,
                ui.scope_id().with(("key", y, x.to_bits())),
                Sense::click(),
            );
            if resp.hovered() {
                let x = x + wide / 2.0;
                keys.pointed = Some(Spot { row: y, x });
            }
            let look = match chosen {
                Some(at) if at == (y, i) => Look::Chosen,
                None if resp.hovered() => Look::Pointed,
                _ => Look::Plain,
            };
            draw(ui, *key, rect, look, keys, language);
            if resp.clicked() {
                pressed = press(*key, keys, text).or(pressed);
            }
        }
    }
    pressed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    Pointed,
    /// The arrows are on it.
    Chosen,
}

fn draw(ui: &Ui, key: Key, rect: Rect, look: Look, keys: &Keyboard, language: &str) {
    let painter = ui.painter();
    let color = match key {
        Key::Letter(_) | Key::Space => theme::DIAL,
        _ => theme::ACCENT,
    };
    let is_on = key == Key::Shift && keys.is_shifted;
    let (fill, color, line) = match (is_on, look != Look::Plain) {
        (true, _) => (color, theme::CANVAS, color),
        (false, true) => (theme::HOVER, color, color),
        (false, false) => (theme::CANVAS, color, color),
    };
    let line = match look {
        // In white if the key itself is filled with its color.
        Look::Chosen if is_on => Stroke::new(CHOSEN, theme::DIAL),
        Look::Chosen => Stroke::new(CHOSEN, line),
        _ => Stroke::new(1.0, line),
    };
    painter.rect(rect, theme::RADIUS, fill, line, StrokeKind::Inside);
    let write = |text: &str, size: f32| {
        let font = FontId::proportional(size);
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    };
    let icon = |icon: Icon, color: Color32| {
        let place = Rect::from_center_size(rect.center(), vec2(TEXT, TEXT));
        icon.paint(painter, place, color);
    };
    match key {
        Key::Letter(c) => write(&cased(c, keys.is_shifted).to_string(), TEXT),
        Key::Shift => icon(Icon::ArrowUp, color),
        Key::Symbols if keys.has_symbols => write("ABC", SMALL_TEXT),
        Key::Symbols => write("!#1", SMALL_TEXT),
        Key::Language => icon(Icon::Wikis, color),
        Key::Space => write(language, SMALL_TEXT),
        Key::Erase => icon(Icon::Delete, color),
        Key::Enter => icon(Icon::Return, color),
    }
}

fn cased(c: char, is_capital: bool) -> char {
    if is_capital {
        c.to_uppercase().next().unwrap_or(c)
    } else {
        c
    }
}

fn press(key: Key, keys: &mut Keyboard, text: &mut String) -> Option<Pressed> {
    match key {
        Key::Letter(TONOS) => {
            let last = text.chars().last()?;
            let (_, with) = ACCENTED.iter().find(|(c, _)| *c == last)?;
            text.pop();
            text.push(*with);
        }
        Key::Letter(c) => {
            text.push(cased(c, keys.is_shifted));
            keys.is_shifted = false;
        }
        Key::Space => text.push(' '),
        Key::Erase => {
            text.pop();
        }
        Key::Shift => {
            keys.is_shifted = !keys.is_shifted;
            return None;
        }
        Key::Symbols => {
            keys.has_symbols = !keys.has_symbols;
            keys.is_shifted = false;
            return None;
        }
        Key::Language => {
            keys.has_symbols = false;
            return Some(Pressed::Language);
        }
        Key::Enter => return Some(Pressed::Enter),
    }
    Some(Pressed::Wrote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_their_own_places() {
        for (is_greek, has_symbols) in [(false, false), (true, false), (false, true)] {
            for row in rows(is_greek, has_symbols) {
                for pair in row.windows(2) {
                    assert!(pair[0].1 + pair[0].2 <= pair[1].1 + 1e-4, "{pair:?}");
                }
                let (_, x, wide) = row.last().unwrap();
                assert!(x + wide <= ACROSS + 1e-4, "{row:?}");
            }
        }
        // The same places in both languages.
        let places = |is_greek| {
            let place = |(_, x, wide): Placed| (x.to_bits(), wide.to_bits());
            rows(is_greek, false).map(|row| row.into_iter().map(place).collect::<Vec<_>>())
        };
        assert_eq!(places(true), places(false));
        assert_eq!(rows(true, false)[1][1], (Key::Letter('ς'), 1.0, 1.0));
    }

    #[test]
    fn the_arrows_go_from_key_to_key() {
        let rows = rows(false, false);
        let mut keys = Keyboard::default();
        let mut go = |ask| {
            keys.step(&rows, ask);
            let at = keys.chosen.unwrap();
            rows[at.row][nearest(&rows[at.row], at.x)].0
        };
        let letter = Key::Letter;
        assert_eq!(go(Ask::Right), letter('g'), "the first shows where it is");
        assert_eq!(go(Ask::Right), letter('h'));
        assert_eq!(go(Ask::Down), letter('b'));
        assert_eq!(go(Ask::Down), Key::Space);
        assert_eq!(go(Ask::Down), Key::Space, "there's no more below");
        assert_eq!(go(Ask::Up), letter('b'), "back to where it came from");
        assert_eq!(go(Ask::Left), letter('v'));
        for _ in 0..4 {
            go(Ask::Left);
        }
        assert_eq!(go(Ask::Left), Key::Erase, "around the end");
        assert_eq!(go(Ask::Right), Key::Shift);
        for _ in 0..9 {
            go(Ask::Up);
        }
        assert_eq!(go(Ask::Up), letter('1'));
    }

    #[test]
    fn every_key_can_be_reached() {
        for (is_greek, has_symbols) in [(false, false), (true, false), (false, true)] {
            let rows = rows(is_greek, has_symbols);
            for (y, row) in rows.iter().enumerate() {
                let mut keys = Keyboard {
                    chosen: Some(Spot { row: y, x: 5.0 }),
                    ..Keyboard::default()
                };
                let mut seen = vec![false; row.len()];
                for _ in 0..row.len() {
                    keys.step(&rows, Ask::Right);
                    seen[nearest(row, keys.chosen.unwrap().x)] = true;
                }
                assert!(seen.iter().all(|s| *s), "{row:?}");
            }
        }
    }

    #[test]
    fn the_arrows_start_where_the_pointer_is() {
        let mut keys = Keyboard {
            pointed: Some(Spot { row: 1, x: 0.5 }),
            ..Keyboard::default()
        };
        keys.step(&rows(false, false), Ask::Right);
        assert_eq!(keys.chosen, Some(Spot { row: 1, x: 1.5 }));
        keys.let_go();
        assert_eq!(keys.chosen, None);
    }

    #[test]
    fn writes_what_is_pressed() {
        let mut keys = Keyboard::default();
        let mut text = String::new();
        let mut write = |key| press(key, &mut keys, &mut text);
        write(Key::Shift);
        for c in "λα΄μπα΄΄".chars() {
            write(Key::Letter(c));
        }
        write(Key::Space);
        write(Key::Erase);
        assert_eq!(write(Key::Enter), Some(Pressed::Enter));
        assert_eq!(text, "Λάμπά");
    }
}
