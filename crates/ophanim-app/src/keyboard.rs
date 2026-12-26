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
    let rows = rows(is_greek, keys.has_symbols);
    let high = rows.len() as f32 * (HIGH + BETWEEN) - BETWEEN;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    let mut pressed = None;
    for (y, row) in rows.iter().enumerate() {
        for (key, x, wide) in row {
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
            draw(ui, *key, rect, resp.hovered(), keys, language);
            if resp.clicked() {
                pressed = press(*key, keys, text).or(pressed);
            }
        }
    }
    pressed
}

fn draw(ui: &Ui, key: Key, rect: Rect, is_hovered: bool, keys: &Keyboard, language: &str) {
    let painter = ui.painter();
    let color = match key {
        Key::Letter(_) | Key::Space => theme::DIAL,
        _ => theme::ACCENT,
    };
    let is_on = key == Key::Shift && keys.is_shifted;
    let (fill, color, line) = match (is_on, is_hovered) {
        (true, _) => (color, theme::CANVAS, color),
        (false, true) => (theme::HOVER, color, color),
        (false, false) => (theme::CANVAS, color, color),
    };
    let line = Stroke::new(1.0, line);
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
