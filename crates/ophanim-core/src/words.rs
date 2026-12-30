//! What a typed word asks for: `3 balls`, `red ball`, `door 80x210`, `snow heavy`, `1:25`.

use crate::catalog::THINGS;
use crate::drawing::Rgb;
use crate::events::Kind;
use crate::greek::{self, plain};
use crate::solid::Shader;
use crate::units::Unit;
use crate::view::parse_scale;

/// The most of a thing at once.
const MOST: usize = 50;
/// How many matches are shown.
pub const SHOWN: usize = 3;
/// Dimensions this small in a word's size are centimetres, as they're said: `door 80x210`.
const CM_UP_TO: f64 = 500.0;

/// Something the app does, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Grid,
    Snap,
    Sizes,
    Areas,
    Sectors,
    Forces,
    /// The edges and corners things are made of.
    Topology,
    HiddenLines,
    Map,
    Clear,
    Undo,
    Redo,
    NewVersion,
    NextVersion,
    PreviousVersion,
    Duplicate,
    Group,
    Ungroup,
    Lock,
    Unlock,
    /// The previous version under this one.
    Onionskin,
    FullScreen,
    AllDisplays,
    Play,
    Save,
    Open,
    New,
    Export,
    Tray,
    Measure,
    Annotate,
    Notes,
    Calibrate,
    /// The sheet of paper at its real size.
    Paper,
    /// The L-shaped square.
    Square,
    Remote,
    Background,
    Plan,
    Shader(Shader),
    Perspective,
    Units,
    HandDrawn,
    SelectAll,
    Settings,
    Help,
}

pub(crate) const DEEDS: &[(Deed, &[&str])] = &[
    (Deed::Grid, &["grid"]),
    (Deed::Snap, &["snap", "snapping"]),
    (Deed::Sizes, &["dimensions", "sizes"]),
    (Deed::Areas, &["areas", "area"]),
    (Deed::Sectors, &["sectors"]),
    (Deed::Forces, &["forces", "force field"]),
    (Deed::Topology, &["topology", "mesh", "wireframe"]),
    (Deed::HiddenLines, &["hidden lines"]),
    (Deed::Map, &["map", "minimap"]),
    (Deed::Clear, &["clear", "delete all"]),
    (Deed::Undo, &["undo"]),
    (Deed::Redo, &["redo"]),
    (Deed::NewVersion, &["new version", "version"]),
    (Deed::NextVersion, &["next version", "next"]),
    (Deed::PreviousVersion, &["previous version", "previous"]),
    (Deed::Duplicate, &["duplicate", "copy"]),
    (Deed::Group, &["group"]),
    (Deed::Ungroup, &["ungroup"]),
    (Deed::Lock, &["lock"]),
    (Deed::Unlock, &["unlock"]),
    (Deed::Onionskin, &["onionskin", "onion skin"]),
    (Deed::FullScreen, &["full screen", "fullscreen"]),
    (Deed::AllDisplays, &["all displays"]),
    (Deed::Play, &["play"]),
    (Deed::Save, &["save"]),
    (Deed::Open, &["open"]),
    (Deed::New, &["new"]),
    (Deed::Export, &["export", "svg", "png"]),
    (Deed::Tray, &["stencil", "tray", "objects"]),
    (Deed::Measure, &["measure"]),
    (Deed::Annotate, &["annotate", "note"]),
    (Deed::Notes, &["notes"]),
    (Deed::Calibrate, &["calibrate"]),
    (Deed::Paper, &["paper", "card", "a4", "letter"]),
    (Deed::Square, &["l-shape", "l shape", "set square", "ruler"]),
    (Deed::Remote, &["remote", "wii"]),
    (Deed::Background, &["background"]),
    (Deed::Plan, &["plan", "from above"]),
    (Deed::Shader(Shader::Line), &["line"]),
    (Deed::Shader(Shader::Cell), &["cell", "anime"]),
    (Deed::Shader(Shader::Clay), &["clay"]),
    (Deed::Perspective, &["perspective"]),
    (Deed::Units, &["units"]),
    (
        Deed::HandDrawn,
        &["lines", "hand drawn", "wobbly", "jittery"],
    ),
    (Deed::SelectAll, &["select all"]),
    (Deed::Settings, &["settings", "options"]),
    (Deed::Help, &["help", "words", "keys", "shortcuts"]),
];

pub(crate) const EVENTS: &[(Kind, &[&str])] = &[
    (Kind::Earthquake, &["earthquake", "quake"]),
    (Kind::Rain, &["rain", "shower"]),
    (
        Kind::Thunderstorm,
        &["thunderstorm", "storm", "thunder", "lightning"],
    ),
    (Kind::Snow, &["snow", "blizzard"]),
    (Kind::Wind, &["wind", "gale"]),
    (Kind::Fog, &["fog", "mist"]),
    (Kind::Night, &["night", "dark", "torch"]),
    (Kind::Fireworks, &["fireworks", "firework"]),
    (Kind::Flood, &["flood", "water"]),
    (Kind::ZeroGravity, &["zero gravity", "space", "weightless"]),
    (Kind::Confetti, &["confetti", "party"]),
    (Kind::Bubbles, &["bubbles"]),
    (Kind::Stars, &["stars"]),
    (Kind::Fire, &["fire", "burn", "flames"]),
    (Kind::Tsunami, &["tsunami", "tidal wave", "wave"]),
    (Kind::Tornado, &["tornado", "twister", "whirlwind"]),
];

pub(crate) const COLORS: &[(&str, Rgb)] = &[
    ("white", Rgb::WHITE),
    ("red", Rgb([0xfa, 0x4d, 0x56])),
    ("orange", Rgb([0xff, 0x83, 0x2b])),
    ("yellow", Rgb([0xf1, 0xc2, 0x1b])),
    ("green", Rgb([0x42, 0xbe, 0x65])),
    ("cyan", Rgb([0x33, 0xb1, 0xff])),
    ("blue", Rgb([0x45, 0x89, 0xff])),
    ("purple", Rgb([0xa5, 0x6e, 0xff])),
    ("pink", Rgb([0xff, 0x7e, 0xb6])),
    ("gray", Rgb([0xa8, 0xa8, 0xa8])),
    ("grey", Rgb([0xa8, 0xa8, 0xa8])),
];

/// How strongly something happens.
pub(crate) const HEAVY: &[&str] = &["heavy", "strong", "hard"];
pub(crate) const LIGHT: &[&str] = &["light", "soft", "weak"];

/// Something from the catalog, or from the user's own by its place among the names given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Thing(usize),
    Own(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    Appear {
        what: What,
        count: usize,
        color: Option<Rgb>,
        /// Width and height, millimetres.
        size: Option<(f64, Option<f64>)>,
    },
    Happen {
        kind: Kind,
        strength: f64,
        /// Until it's stopped.
        stays: bool,
    },
    /// Ends whatever is happening, and playing.
    Stop,
    Do(Deed),
    /// One to so much.
    Scale(f64),
    /// Draws with it.
    Color(Rgb),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Meaning {
    What(What),
    Event(Kind),
    Deed(Deed),
    Stop,
}

/// Every word for a thing of the catalog.
pub(crate) fn thing_words() -> Vec<&'static str> {
    THINGS.iter().flat_map(|t| t.words).copied().collect()
}

/// The names of the user's own objects, as words.
pub(crate) fn own_words(own: &[String]) -> impl Iterator<Item = String> {
    own.iter().map(|n| n.trim().to_lowercase())
}

/// Every word with what it means: each thing's name before its other words.
fn all(own: &[String]) -> Vec<(String, Meaning)> {
    let mut all = Vec::new();
    let mut add = |words: &[&str], m: Meaning| {
        all.extend(words.iter().map(|w| ((*w).to_owned(), m)));
    };
    for (i, thing) in THINGS.iter().enumerate() {
        add(thing.words, Meaning::What(What::Thing(i)));
    }
    for (kind, words) in EVENTS {
        add(words, Meaning::Event(*kind));
    }
    for (deed, words) in DEEDS {
        add(words, Meaning::Deed(*deed));
    }
    add(&["stop"], Meaning::Stop);
    for (english, words) in greek::WORDS {
        let meaning = all.iter().find(|(word, _)| word == english);
        if let Some((_, meaning)) = meaning.cloned() {
            all.extend(words.iter().map(|w| ((*w).to_owned(), meaning)));
        }
    }
    // The user's own win over Ophanim's of the same name.
    let mine = own_words(own).enumerate();
    let mine = mine.map(|(i, n)| (n, Meaning::What(What::Own(i))));
    mine.chain(all)
        .filter(|(word, _)| !word.is_empty())
        .collect()
}

/// A text's words apart from the ones that only say how: number, color, size, strength.
#[derive(Debug, Default)]
struct Read {
    core: Vec<String>,
    /// The words before `core`, as they were typed.
    before: Vec<String>,
    /// Those after it began.
    after: Vec<String>,
    count: Option<usize>,
    color: Option<Rgb>,
    size: Option<(f64, Option<f64>)>,
    strength: Option<f64>,
    stays: bool,
}

fn read(text: &str) -> Read {
    let text = text.to_lowercase();
    let parts: Vec<&str> = text.split_whitespace().collect();
    let mut read = Read::default();
    for (i, part) in parts.iter().enumerate() {
        let is_first = read.core.is_empty();
        if is_first
            && i + 1 < parts.len()
            && let Some(n) = part.parse::<usize>().ok().filter(|n| *n > 0)
        {
            read.count = Some(n.min(MOST));
        } else if let Some(color) = color(part) {
            read.color = Some(color);
        } else if let Some(size) = (!is_first).then(|| size_of(part)).flatten() {
            read.size = Some(size);
        } else {
            let strength = match *part {
                w if HEAVY.contains(&w) || greek::is_heavy(&plain(w)) => Some(2.5),
                w if LIGHT.contains(&w) || greek::is_light(&plain(w)) => Some(0.4),
                _ => None,
            };
            match strength {
                // In Greek it's said before: `δυνατή βροχή`.
                Some(strength) if !is_first || greek::is_greek(part) && i + 1 < parts.len() => {
                    read.strength = Some(strength);
                }
                _ if (*part == "on" || greek::is_on(&plain(part))) && !is_first => {
                    read.stays = true
                }
                _ => {
                    read.core.push((*part).to_owned());
                    continue;
                }
            }
        }
        let side = if read.core.is_empty() {
            &mut read.before
        } else {
            &mut read.after
        };
        side.push((*part).to_owned());
    }
    read
}

fn color(word: &str) -> Option<Rgb> {
    let found = COLORS.iter().find(|(name, _)| *name == word);
    let found = found.map(|(_, color)| *color);
    found.or_else(|| greek::color(&plain(word)))
}

/// `80x210` in centimetres, `800x2100` in millimetres, or with a unit, which counts for a side
/// that has none: `2x3m`.
fn size_of(text: &str) -> Option<(f64, Option<f64>)> {
    if !text.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let text = greek::size(text);
    let sides: Vec<&str> = text.split(['x', '×', '*']).collect();
    let bare: Vec<f64> = sides
        .iter()
        .filter_map(|s| s.replace(',', ".").parse().ok())
        .collect();
    let is_unit = |c: char| !c.is_ascii_digit() && !['.', ','].contains(&c);
    let named = sides.iter().find_map(|s| s.find(is_unit).map(|i| &s[i..]));
    let unit = if bare.len() == sides.len() && bare.iter().all(|v| *v <= CM_UP_TO) {
        Unit::Cm
    } else {
        Unit::Mm
    };
    let parse = |side: &str| match named {
        Some(named) if !side.contains(is_unit) => unit.parse(&format!("{side}{named}")),
        _ => unit.parse(side),
    };
    match sides.as_slice() {
        [w] => Some((parse(w)?, None)),
        [w, h] => Some((parse(w)?, Some(parse(h)?))),
        _ => None,
    }
}

/// A plural as its single: `couches`, `balls`.
fn singles(word: &str) -> impl Iterator<Item = &str> {
    ["es", "s"]
        .into_iter()
        .filter_map(|end| word.strip_suffix(end))
}

/// What a text asks for; `None` if it's no word. `own` are the names of the user's objects.
pub fn wish(text: &str, own: &[String]) -> Option<Wish> {
    let whole = text.trim().to_lowercase();
    let text = whole.as_str();
    let scale = text.strip_prefix("scale").unwrap_or(text).trim();
    if (scale.contains([':', '/']) || scale != text)
        && let Some(scale) = parse_scale(scale)
    {
        return Some(Wish::Scale(scale));
    }
    let all = all(own);
    let find = |word: &str| {
        let as_is = all.iter().find(|(w, _)| w == word);
        let found = as_is.or_else(|| all.iter().find(|(w, _)| plain(w) == plain(word)));
        found.map(|(_, m)| *m)
    };
    // As it stands first: an object may be called `red 5`.
    let read = read(text);
    if let (Some(color), true) = (read.color, read.before.len() == 1 && read.core.is_empty()) {
        return Some(Wish::Color(color));
    }
    let (meaning, read) = match find(text) {
        Some(meaning) => (meaning, Read::default()),
        None => {
            let core = read.core.join(" ");
            let meaning = find(&core).or_else(|| singles(&core).find_map(&find))?;
            (meaning, read)
        }
    };
    Some(match meaning {
        Meaning::What(what) => Wish::Appear {
            what,
            count: read.count.unwrap_or(1),
            color: read.color,
            size: read.size,
        },
        Meaning::Event(kind) => Wish::Happen {
            kind,
            strength: read.strength.unwrap_or(1.0),
            stays: read.stays,
        },
        Meaning::Deed(deed) => Wish::Do(deed),
        Meaning::Stop => Wish::Stop,
    })
}

/// The words that a text could become, best first, with the number, color and size typed with them.
pub fn matches(text: &str, own: &[String]) -> Vec<String> {
    let read = read(text);
    let core = plain(&read.core.join(" "));
    if core.is_empty() {
        return Vec::new();
    }
    let all = all(own);
    let mut found: Vec<(usize, &str, Meaning)> = Vec::new();
    for (word, meaning) in &all {
        let said = plain(word);
        let rank = if said.starts_with(&core) {
            0
        } else if said.split(' ').any(|w| w.starts_with(&core)) {
            1
        } else {
            continue;
        };
        // One word for each meaning.
        if !found.iter().any(|(_, _, m)| m == meaning) {
            found.push((rank * 100 + word.chars().count(), word, *meaning));
        }
    }
    found.sort_by_key(|(rank, _, _)| *rank);
    found
        .iter()
        .take(SHOWN)
        .map(|(_, word, _)| read.with(word))
        .collect()
}

/// The word nearest to one that isn't any.
pub fn nearest(text: &str, own: &[String]) -> Option<String> {
    let read = read(text);
    let core = plain(&read.core.join(" "));
    let all = all(own);
    let (far, word) = all
        .iter()
        .map(|(word, _)| (edits(&core, &plain(word)), word))
        .min_by_key(|(far, _)| *far)?;
    (far * 2 <= core.chars().count().max(2)).then(|| read.with(word))
}

impl Read {
    /// The same text about `word`.
    fn with(&self, word: &str) -> String {
        let of = |words: &'_ [String]| words.join(" ");
        let all = [of(&self.before), word.to_owned(), of(&self.after)];
        all.join(" ").trim().to_owned()
    }
}

/// How many letters must change to make one word of the other (Levenshtein).
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

/// What the words are about, in the order they're listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Objects,
    Actions,
    Events,
    Colors,
    Settings,
}

impl About {
    pub const ALL: [Self; 5] = [
        Self::Objects,
        Self::Actions,
        Self::Events,
        Self::Colors,
        Self::Settings,
    ];
}

impl Deed {
    /// Whether it changes how the drawing looks or is drawn, and not what's in it.
    pub fn is_setting(self) -> bool {
        matches!(
            self,
            Self::Grid
                | Self::Snap
                | Self::Sizes
                | Self::Onionskin
                | Self::Areas
                | Self::Sectors
                | Self::Forces
                | Self::Topology
                | Self::HiddenLines
                | Self::Map
                | Self::Background
                | Self::Plan
                | Self::Shader(_)
                | Self::Perspective
                | Self::Units
                | Self::HandDrawn
                | Self::Settings
        )
    }
}

/// Every word there is, one for each meaning, by what it's about. The user's own are as they
/// are, and the others in Greek if that's asked for.
pub fn list(own: &[String], in_greek: bool) -> [(About, Vec<String>); 5] {
    let mut lists = About::ALL.map(|about| (about, Vec::new()));
    let mut add = |about: About, word: String| {
        if let Some((_, words)) = lists.iter_mut().find(|(a, _)| *a == about) {
            words.push(word);
        }
    };
    let mut seen = Vec::new();
    for (word, meaning) in all(own) {
        let is_own = matches!(meaning, Meaning::What(What::Own(_)));
        if (is_own || greek::is_greek(&word) == in_greek) && !seen.contains(&meaning) {
            seen.push(meaning);
            let about = match meaning {
                Meaning::What(_) => About::Objects,
                Meaning::Event(_) | Meaning::Stop => About::Events,
                Meaning::Deed(deed) if deed.is_setting() => About::Settings,
                Meaning::Deed(_) => About::Actions,
            };
            add(about, word);
        }
    }
    let mut colors: Vec<Rgb> = Vec::new();
    let names = if in_greek { greek::NAMES } else { COLORS };
    for (name, color) in names {
        if !colors.contains(color) {
            colors.push(*color);
            add(About::Colors, (*name).to_owned());
        }
    }
    lists
}

#[cfg(test)]
mod tests {
    use super::*;

    type Asked = (String, usize, Option<Rgb>, Option<(f64, Option<f64>)>);

    fn thing(wish: Option<Wish>) -> Asked {
        match wish {
            Some(Wish::Appear {
                what: What::Thing(i),
                count,
                color,
                size,
            }) => (THINGS[i].words[0].to_owned(), count, color, size),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_word_is_known_in_greek_too() {
        let [english, greek] = [false, true].map(|in_greek| list(&[], in_greek));
        for ((_, a), (_, b)) in english.iter().zip(&greek) {
            // Things seen from above have no word of their own.
            let a = a.iter().filter(|w| !w.contains("from above"));
            assert_eq!(a.count(), b.len(), "{b:?}");
        }
        let of = |text| thing(wish(text, &[]));
        let red = Some(Rgb([0xfa, 0x4d, 0x56]));
        assert_eq!(of("3 κόκκινες μπάλες"), ("ball".into(), 3, red, None));
        assert_eq!(of("ΣΚΥΛΟΣ").0, "dog");
        assert_eq!(of("πορτα 80χ210").3, Some((800.0, Some(2100.0))));
        assert_eq!(of("τραπέζι 1,8μ").3, Some((1800.0, None)));
        let rain = Wish::Happen {
            kind: Kind::Rain,
            strength: 2.5,
            stays: true,
        };
        assert_eq!(wish("δυνατή βροχή συνέχεια", &[]), Some(rain));
        assert_eq!(matches("2 γατ", &[])[0], "2 γάτα");
        assert_eq!(nearest("σισμος", &[]).as_deref(), Some("σεισμός"));
    }

    #[test]
    fn every_greek_word_means_what_its_english_one_does() {
        let mut seen = std::collections::HashSet::new();
        for (english, words) in greek::WORDS {
            let meant = wish(english, &[]);
            assert!(meant.is_some(), "{english}");
            for word in *words {
                assert_eq!(wish(word, &[]), meant, "{word}");
                assert!(seen.insert(plain(word)), "{word} is there twice");
            }
        }
    }

    #[test]
    fn a_word_can_have_a_number_a_color_and_a_size() {
        let of = |text| thing(wish(text, &[]));
        assert_eq!(of("3 balls"), ("ball".into(), 3, None, None));
        assert_eq!(of("2 couches"), ("sofa".into(), 2, None, None));
        let red = Some(Rgb([0xfa, 0x4d, 0x56]));
        assert_eq!(of(" Red  Ball "), ("ball".into(), 1, red, None));
        let size = |w, h| Some((w, h));
        assert_eq!(of("door 80x210").3, size(800.0, Some(2100.0)));
        assert_eq!(of("door 800x2100").3, size(800.0, Some(2100.0)));
        assert_eq!(of("door 80,5x210").3, size(805.0, Some(2100.0)));
        assert_eq!(of("door 80x210cm").3, size(800.0, Some(2100.0)));
        assert_eq!(of("table 1.5x2m").3, size(1500.0, Some(2000.0)));
        assert_eq!(
            of("99999 red balls 1m"),
            ("ball".into(), MOST, red, size(1000.0, None))
        );
        assert_eq!(of("seesaw from above").0, "seesaw from above");
        for none in ["", "3", "3 red", "blorb", "door door", "0 balls"] {
            assert_eq!(wish(none, &[]), None, "{none}");
        }
    }

    #[test]
    fn events_have_a_strength_and_can_stay() {
        let happen = |kind, strength, stays| {
            Some(Wish::Happen {
                kind,
                strength,
                stays,
            })
        };
        assert_eq!(wish("snow heavy", &[]), happen(Kind::Snow, 2.5, false));
        assert_eq!(wish("rain on", &[]), happen(Kind::Rain, 1.0, true));
        assert_eq!(wish("storm", &[]), happen(Kind::Thunderstorm, 1.0, false));
        assert_eq!(wish("stop", &[]), Some(Wish::Stop));
        assert_eq!(wish("full screen", &[]), Some(Wish::Do(Deed::FullScreen)));
        assert_eq!(wish("scale 25", &[]), Some(Wish::Scale(25.0)));
        assert_eq!(wish("Scale 25", &[]), Some(Wish::Scale(25.0)));
        assert_eq!(wish("1:25", &[]), Some(Wish::Scale(25.0)));
        for (word, deed) in [
            ("next version", Deed::NextVersion),
            ("previous", Deed::PreviousVersion),
            ("duplicate", Deed::Duplicate),
            ("ungroup", Deed::Ungroup),
            ("ξεκλείδωμα", Deed::Unlock),
        ] {
            assert_eq!(wish(word, &[]), Some(Wish::Do(deed)), "{word}");
        }
        let red = Rgb([0xfa, 0x4d, 0x56]);
        assert_eq!(wish("Red", &[]), Some(Wish::Color(red)));
        assert_eq!(wish("κόκκινο", &[]), Some(Wish::Color(red)));
    }

    #[test]
    fn ones_own_objects_are_words_and_come_first() {
        let own = ["Red 5".to_owned(), "chair".to_owned()];
        let what = |text| match wish(text, &own) {
            Some(Wish::Appear { what, count, .. }) => (what, count),
            other => panic!("{other:?}"),
        };
        assert_eq!(what("red 5"), (What::Own(0), 1));
        assert_eq!(what("4 chairs"), (What::Own(1), 4));
    }

    #[test]
    fn a_few_letters_are_enough_and_a_slip_is_guessed() {
        assert_eq!(matches("bal", &[])[..2], ["ball", "balloon"]);
        assert_eq!(matches("3 blue ball", &[])[0], "3 blue ball");
        assert_eq!(matches("2 tab red 1.8m", &[])[0], "2 table red 1.8m");
        assert_eq!(matches("t", &[]).len(), SHOWN);
        assert!(matches("", &[]).is_empty());
        assert_eq!(nearest("earthqake", &[]).as_deref(), Some("earthquake"));
        assert_eq!(nearest("2 bols", &[]).as_deref(), Some("2 ball"));
        assert_eq!(nearest("xyzzyqqq", &[]), None);
    }

    #[test]
    fn help_names_every_word_that_works() {
        for in_greek in [false, true] {
            for (about, words) in list(&[], in_greek) {
                assert!(!words.is_empty(), "{about:?}");
                for word in words {
                    assert!(wish(&word, &[]).is_some(), "{word}");
                }
            }
        }
    }
}
