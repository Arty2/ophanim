//! What a small text file beside one of the user's objects says about it: `shelf.toml` beside
//! `shelf.svg`. It's never needed.

use serde::Deserialize;

use crate::board::Stamp;
use crate::drawing::{Motion, Role, Use};
use crate::geom::{Bounds, pt};

/// The largest such file that's read, bytes.
pub const LARGEST: u64 = 64 << 10;
/// The most other words of one object.
const MOST_WORDS: usize = 20;
/// The most letters of one: no one types a longer one, and it has to be shown.
const LONGEST: usize = 60;

/// Such a file that isn't one, from which line on. Not what's in it: that's the user's own, and
/// Debug's report has every warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("line {line} says something that isn't known")]
pub struct Unknown {
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct About {
    /// Other words it's found by.
    pub words: Vec<String>,
    /// Whether it stands on the floor when it's asked for by a word, rather than where the
    /// pointer is.
    pub floor: bool,
    /// What it does while the drawing plays.
    pub play: Plays,
}

/// The words are those of an object's menu, and what people can do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Plays {
    /// As it's drawn.
    #[default]
    Fixed,
    Falls,
    Swings,
    Turns,
    Slides,
    Flies,
    /// People pass in front of it.
    Behind,
    /// So they do, and jump onto it.
    Stand,
}

impl About {
    /// # Errors
    /// It isn't TOML, or one of the values isn't known.
    pub fn read(text: &str) -> Result<Self, Unknown> {
        let mut about: Self = toml::from_str(text).map_err(|e| {
            let from = e.span().map_or(0, |span| span.start);
            let before = text.bytes().take(from);
            Unknown {
                line: 1 + before.filter(|b| *b == b'\n').count(),
            }
        })?;
        let is_word = |w: &String| {
            !w.trim().is_empty() && w.chars().count() <= LONGEST && !w.contains(char::is_control)
        };
        about.words.retain(is_word);
        about.words.truncate(MOST_WORDS);
        Ok(about)
    }

    /// The object, which does what's said here.
    pub fn applied(&self, mut stamp: Stamp) -> Stamp {
        let all = stamp.objects.iter().map(|(shape, ..)| shape.bounds());
        let Some(all) = all.reduce(Bounds::union) else {
            return stamp;
        };
        for (_, traits, ..) in &mut stamp.objects {
            // About the middle of all of it, so that its parts stay together.
            let middle = all.center();
            let motion = match self.play {
                Plays::Fixed => continue,
                Plays::Falls => Motion::Loose,
                Plays::Swings => Motion::Hinge(pt(middle.x, all.min.y)),
                Plays::Turns => Motion::Motor(middle),
                Plays::Slides => Motion::Slider,
                Plays::Flies => Motion::Propeller,
                Plays::Behind | Plays::Stand => {
                    let is_top = self.play == Plays::Stand;
                    traits.role = Some(Role {
                        what: if is_top { Use::Stand } else { Use::Behind },
                        from: all.min,
                        to: pt(all.max.x, all.min.y),
                    });
                    continue;
                }
            };
            traits.motion = motion;
        }
        stamp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{Shape, Traits};
    use crate::picture::Pictures;

    #[test]
    fn a_file_says_what_an_object_is_and_does() {
        let about =
            About::read("words = [\"rack\", \" \"]\nfloor = true\nplay = \"turns\"").unwrap();
        assert_eq!(about.words, ["rack"]);
        assert!(about.floor);
        let line = Shape::Line {
            a: pt(-100.0, -200.0),
            b: pt(100.0, 0.0),
        };
        let stamp = Stamp::of_picture(line, Pictures::default());
        let turns = about.applied(stamp.clone());
        assert_eq!(turns.objects[0].1.motion, Motion::Motor(pt(0.0, -100.0)));
        assert_eq!(
            About::default().applied(stamp).objects[0].1,
            Traits::default()
        );
        assert_eq!(About::read("").unwrap(), About::default());
        for bad in ["play = \"dances\"", "words = 3", "<svg>"] {
            About::read(bad).unwrap_err();
        }
        let wrong = About::read("floor = true\nplay = \"my secret\"").unwrap_err();
        assert_eq!(wrong, Unknown { line: 2 });
        assert!(!wrong.to_string().contains("secret"));
    }

    #[test]
    fn no_file_however_damaged_does_any_harm() {
        let long = LARGEST as usize;
        // As large as they're read, and as deep, as long or as many as that allows.
        let mut all = vec![
            "[".repeat(long),
            format!("words = {}", "[".repeat(long - 8)),
            format!("play = {}", "{a=".repeat(long / 3 - 3)),
            format!("{}=1", "a.".repeat(long / 2 - 2)),
            format!("words = [\"{}\"]", "w".repeat(long - 12)),
            format!("words = [{}]", "\"w\",".repeat(long / 4 - 3)),
            format!("floor = {}", "9".repeat(long - 8)),
            (0..long / 8).map(|i| format!("[a{i}]\n")).collect(),
            (0..long / 8).map(|i| format!("a{i}=1\n")).collect(),
            "words = [\"\\u0000\", \"a\\nb\", \"\\u202e\"]".to_owned(),
            "play = \"\\UFFFFFFFF\"".to_owned(),
            "words = [\"a\"]\nwords = [\"b\"]".to_owned(),
        ];
        let mut dice = 0;
        let mut roll = |most: usize| {
            dice += 1;
            (crate::hand::hash(dice) * most as f64) as usize
        };
        let good = "words = [\"rack\", 'é']\nfloor = true\nplay = \"stand\" # it stands\n";
        for _ in 0..20_000 {
            let mut bytes = good.as_bytes().to_vec();
            for _ in 0..=roll(5) {
                let at = roll(bytes.len());
                match roll(3) {
                    0 => bytes[at] = roll(256) as u8,
                    1 => bytes.insert(at, b"[]{}\"'=.\n\\#-9"[roll(13)]),
                    _ => bytes.truncate(at.max(1)),
                }
            }
            all.push(String::from_utf8_lossy(&bytes).into_owned());
        }
        let line = Shape::Line {
            a: pt(-100.0, -200.0),
            b: pt(100.0, 0.0),
        };
        let stamp = Stamp::of_picture(line, Pictures::default());
        for text in all {
            if let Ok(about) = About::read(&text) {
                assert!(about.words.len() <= MOST_WORDS);
                assert!(about.words.iter().all(|w| w.chars().count() <= LONGEST));
                let now = about.applied(stamp.clone());
                assert_eq!(now.objects.len(), 1);
            }
        }
    }
}
