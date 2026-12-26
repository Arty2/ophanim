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
    pub fn read(text: &str) -> Result<Self, toml::de::Error> {
        let mut about: Self = toml::from_str(text)?;
        about.words.retain(|w| !w.trim().is_empty());
        about.words.truncate(MOST_WORDS);
        Ok(about)
    }

    /// The object, which does what's said here.
    pub fn applied(&self, mut stamp: Stamp) -> Stamp {
        let all = stamp.objects.iter().map(|(shape, _, _)| shape.bounds());
        let Some(all) = all.reduce(Bounds::union) else {
            return stamp;
        };
        for (_, traits, _) in &mut stamp.objects {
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
    }
}
