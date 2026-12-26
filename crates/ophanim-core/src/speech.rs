//! What can be said instead of typed: the phrases to listen for, and what was heard as it
//! would be typed. Listening for these alone is surer than for any word there is.

use crate::words::{COLORS, DEEDS, EVENTS, HEAVY, LIGHT, own_words, thing_words};

/// Words of which one is said, at this place in a phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub words: Vec<String>,
    /// It can be left out.
    pub is_optional: bool,
}

/// The slots of a phrase, in order.
pub type Phrase = Vec<Slot>;

const ARTICLES: [&str; 3] = ["a", "an", "the"];
/// By their value.
const NUMBERS: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
/// From twenty on.
const TENS: [&str; 4] = ["twenty", "thirty", "forty", "fifty"];
/// The most that's listened for.
const MOST: usize = 50;

fn number(n: usize) -> String {
    if let Some(word) = NUMBERS.get(n) {
        return (*word).to_owned();
    }
    let ten = TENS[(n / 10 - 2).min(TENS.len() - 1)];
    match n % 10 {
        0 => ten.to_owned(),
        one => format!("{ten} {}", NUMBERS[one]),
    }
}

/// The number that `words` start with, and how many of them it takes.
fn value(words: &[&str]) -> Option<(usize, usize)> {
    let first = words.first()?;
    if let Some(n) = NUMBERS.iter().position(|w| w == first) {
        return Some((n, 1));
    }
    let ten = 20 + 10 * TENS.iter().position(|w| w == first)?;
    let one = words
        .get(1)
        .and_then(|w| NUMBERS[..10].iter().position(|n| n == w))
        .filter(|n| *n > 0);
    Some(one.map_or((ten, 1), |one| (ten + one, 2)))
}

/// Whether an English engine can tell how it's said.
fn can_be_said(word: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_alphabetic() || c == ' ' || c == '\'';
    !word.trim().is_empty() && word.chars().all(is_plain)
}

fn plural(word: &str) -> Option<String> {
    if word.contains(' ') || word.ends_with('s') {
        return None;
    }
    let hisses = ["x", "ch", "sh"].iter().any(|end| word.ends_with(end));
    Some(format!("{word}{}", if hisses { "es" } else { "s" }))
}

/// Everything to listen for. `own` are the names of the user's objects.
pub fn phrases(own: &[String]) -> Vec<Phrase> {
    let slot = |words: Vec<String>, is_optional| Slot { words, is_optional };
    let owned = |words: &[&str]| -> Vec<String> { words.iter().map(|w| (*w).to_owned()).collect() };
    let mut things: Vec<String> = own_words(own).chain(owned(&thing_words())).collect();
    things.retain(|w| can_be_said(w));
    things.extend(things.iter().filter_map(|w| plural(w)).collect::<Vec<_>>());
    // One of the user's may be called as one of Ophanim's.
    things.sort_unstable();
    things.dedup();
    let counts = owned(&ARTICLES).into_iter().chain((1..=MOST).map(number));
    let colors: Vec<&str> = COLORS.iter().map(|(name, _)| *name).collect();
    let strengths = owned(&[HEAVY, LIGHT].concat());
    let events: Vec<&str> = EVENTS.iter().flat_map(|(_, w)| *w).copied().collect();
    let deeds = DEEDS.iter().flat_map(|(_, w)| *w).copied();
    vec![
        vec![
            slot(counts.collect(), true),
            slot(owned(&colors), true),
            slot(things, false),
        ],
        vec![
            slot(strengths, true),
            slot(owned(&events), false),
            slot(owned(&["on"]), true),
        ],
        vec![slot(
            owned(&deeds.chain(["stop"]).collect::<Vec<_>>()),
            false,
        )],
        vec![
            slot(owned(&["scale"]), false),
            slot((1..=MOST).map(number).collect(), false),
        ],
    ]
}

/// What was said, as it's typed: `three red balls` is `3 red balls`, `heavy rain` is
/// `rain heavy`.
pub fn typed(said: &str, own: &[String]) -> String {
    let said = said.trim().to_lowercase();
    if own_words(own).any(|w| w == said) {
        return said;
    }
    let mut words: Vec<&str> = said.split_whitespace().collect();
    if words.len() > 1 {
        if ARTICLES.contains(&words[0]) {
            words.remove(0);
        } else if HEAVY.contains(&words[0]) || LIGHT.contains(&words[0]) {
            words.rotate_left(1);
        }
    }
    let at = usize::from(words.first() == Some(&"scale"));
    // `zero gravity` starts with no number of things.
    match value(&words[at.min(words.len())..]).filter(|(n, _)| *n > 0) {
        Some((n, long)) => {
            let n = n.to_string();
            words.splice(at..at + long, [n.as_str()]);
            words.join(" ")
        }
        None => words.join(" "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::{Wish, wish};

    /// Each phrase with each word once, the other slots at their first word and left out.
    fn all_said(own: &[String]) -> Vec<String> {
        let mut said = Vec::new();
        for phrase in phrases(own) {
            for (i, slot) in phrase.iter().enumerate() {
                for word in &slot.words {
                    for full in [false, true] {
                        let words = phrase.iter().enumerate().filter_map(|(k, s)| match k == i {
                            true => Some(word.as_str()),
                            false if s.is_optional && !full => None,
                            false => s.words.first().map(String::as_str),
                        });
                        said.push(words.collect::<Vec<_>>().join(" "));
                    }
                }
            }
        }
        said
    }

    #[test]
    fn everything_listened_for_is_understood() {
        let own = ["Big Lamp", "plan 2", "chair", "λάμπα"].map(str::to_owned);
        for said in all_said(&own) {
            let typed = typed(&said, &own);
            assert!(wish(&typed, &own).is_some(), "{said}: {typed}");
        }
    }

    #[test]
    fn what_is_heard_is_written_as_it_is_typed() {
        for (said, is) in [
            ("three red balls", "3 red balls"),
            ("Twenty one dominoes", "21 dominoes"),
            ("a chair", "chair"),
            ("heavy rain on", "rain on heavy"),
            ("zero gravity", "zero gravity"),
            ("scale twenty five", "scale 25"),
            ("stop", "stop"),
            ("", ""),
        ] {
            assert_eq!(typed(said, &[]), is);
        }
        assert_eq!(wish("scale 25", &[]), Some(Wish::Scale(25.0)));
        let own = ["two towers".to_owned()];
        assert_eq!(typed("two towers", &own), "two towers");
    }

    #[test]
    fn numbers_are_read_as_they_are_said() {
        for n in 1..=MOST {
            let said = number(n);
            let words: Vec<&str> = said.split(' ').collect();
            assert_eq!(value(&words), Some((n, words.len())), "{said}");
        }
    }
}
