//! The monitors in a drawing, which can show what Seraphim does: what each is called, and the
//! proportions it can have.

use crate::drawing::{Drawing, Object, Shape};
use crate::geom::pt;
use crate::model;
use crate::size::{self, Ratio};

/// The longest nickname, characters: as in Seraphim.
pub const LONGEST: usize = 40;

/// Whether it can show what Seraphim does.
pub fn is_one(shape: &Shape) -> bool {
    match shape {
        Shape::Screen { .. } => true,
        Shape::Model(model) => model.kind().is_monitor(),
        _ => false,
    }
}

/// All of them, in the order they were made: moving one to the front changes nothing.
pub fn all(drawing: &Drawing) -> Vec<&Object> {
    let objects = drawing.objects().iter().map(|o| &**o);
    let mut all: Vec<_> = objects.filter(|o| is_one(&o.shape)).collect();
    all.sort_by_key(|o| o.id.0);
    all
}

/// The number of a monitor among [`all`], in small Latin numerals: `iv`.
pub fn numeral(mut n: usize) -> String {
    const PARTS: [(usize, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut text = String::new();
    for (worth, letters) in PARTS {
        text += &letters.repeat(n / worth);
        n %= worth;
    }
    text
}

/// A nickname as it's kept: one line, not too long. `None` if nothing's left.
pub fn tidy(name: &str) -> Option<String> {
    let line = name.chars().map(|c| if c.is_control() { ' ' } else { c });
    let line: String = line.collect();
    let short: String = line.trim().chars().take(LONGEST).collect();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_owned())
}

/// What one with no nickname joins as: `base`, or with the first number that's free here and
/// among the `others`, which may be in other drawings.
pub fn free_name(drawing: &Drawing, others: &[&str], base: &str) -> String {
    let is_taken = |name: &str| {
        let mut names = all(drawing)
            .into_iter()
            .filter_map(|o| o.nickname.as_deref());
        others.contains(&name) || names.any(|n| n == name)
    };
    let numbered = (2..).map(|n| format!("{base} {n}"));
    let mut names = std::iter::once(base.to_owned()).chain(numbered);
    names.find(|n| !is_taken(n)).unwrap_or_default()
}

/// Whether [`free_name`] makes such a name of `base`.
pub fn is_free_name(name: &str, base: &str) -> bool {
    name.strip_prefix(base).is_some_and(|rest| {
        let n = rest.strip_prefix(' ').and_then(|n| n.parse::<u32>().ok());
        rest.is_empty() || n.is_some_and(|n| n > 1)
    })
}

/// The proportions it can be given: a real monitor is only turned.
pub fn ratios(shape: &Shape) -> &'static [Ratio] {
    match shape {
        Shape::Screen { .. } => &size::RATIOS,
        Shape::Model(model) if model.kind().is_monitor() => &[size::LANDSCAPE, size::PORTRAIT],
        _ => &[],
    }
}

/// How many quarter turns clockwise it's turned, about.
pub fn quarter(shape: &Shape) -> u8 {
    match shape {
        Shape::Model(model) => model.quarter(),
        shape => model::quarter(shape.turn()),
    }
}

/// Whether it's turned onto a side.
pub fn is_on_side(shape: &Shape) -> bool {
    quarter(shape) % 2 == 1
}

/// Whether it stands upright, taller than wide, if it's a monitor.
pub fn portrait(shape: &Shape) -> Option<bool> {
    let is_tall = match shape {
        Shape::Screen { .. } => shape.frame().height() > shape.frame().width(),
        Shape::Model(model) => model.portrait()?,
        _ => return None,
    };
    Some(is_tall != is_on_side(shape))
}

/// Those it has as it stands, if they're usual ones.
pub fn ratio(shape: &Shape) -> Option<Ratio> {
    match shape {
        Shape::Screen { .. } => {
            let b = shape.frame();
            let size = if is_on_side(shape) {
                pt(b.height(), b.width())
            } else {
                pt(b.width(), b.height())
            };
            Ratio::of(size)
        }
        _ => portrait(shape).map(|is_upright| {
            if is_upright {
                size::PORTRAIT
            } else {
                size::LANDSCAPE
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_of_other_drawings_have_names_too() {
        let drawing = Drawing::default();
        let name = |others: &[&str]| free_name(&drawing, others, "Ophanim");
        assert_eq!(name(&["Stage"]), "Ophanim");
        assert_eq!(name(&["Ophanim", "Ophanim 2"]), "Ophanim 3");
        let is_made = |name: &str| is_free_name(name, "Ophanim");
        assert!(is_made("Ophanim") && is_made("Ophanim 3"));
        assert!(!is_made("Ophanim 1") && !is_made("Ophanimal") && !is_made("Stage"));
    }

    #[test]
    fn one_on_its_side_is_a_portrait_one() {
        let screen = |turn| Shape::Screen {
            a: pt(0.0, 0.0),
            b: pt(1600.0, 900.0),
            turn,
        };
        let turns = [(0.0, false), (90.0, true), (180.0, false), (-80.0, true)];
        for (turn, is_upright) in turns {
            let shape = screen(turn);
            assert_eq!(portrait(&shape), Some(is_upright), "{turn}");
            let glass = shape.glass().unwrap().upright();
            assert_eq!(glass.size.y > glass.size.x, is_upright, "{turn}");
            // Its picture stands, isn't mirrored, and is on the same place.
            assert!(glass.down.y > 0.9 && glass.across.x > 0.9, "{turn}");
            let middle =
                glass.corner + (glass.across * glass.size.x + glass.down * glass.size.y) * 0.5;
            assert!(middle.dist(pt(800.0, 450.0)) < 1e-6, "{turn}");
        }
        assert_eq!(ratio(&screen(90.0)), Some(size::PORTRAIT));
        assert_eq!(ratio(&screen(5.0)), Some(size::LANDSCAPE));
        // Halfway, what's told and what's painted agree.
        for turn in (0..24).map(|n| f64::from(n) * 15.0) {
            let glass = screen(turn).glass().unwrap().upright();
            let is_upright = glass.size.y > glass.size.x;
            assert_eq!(portrait(&screen(turn)), Some(is_upright), "{turn}");
            assert!(glass.down.y > 0.7, "{turn}");
        }
        let shown = |b| {
            let shape = Shape::Screen {
                a: pt(0.0, 0.0),
                b,
                turn: 90.0,
            };
            ratio(&shape).map(|r| r.to_string())
        };
        assert_eq!(shown(pt(1600.0, 1000.0)).as_deref(), Some("10:16"));
        assert_eq!(shown(pt(1000.0, 1600.0)).as_deref(), Some("16:10"));
    }

    #[test]
    fn numbers_are_latin() {
        let first: Vec<_> = (1..=10).map(numeral).collect();
        let latin = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x"];
        assert_eq!(first, latin);
        assert_eq!([14, 49, 1994].map(numeral), ["xiv", "xlix", "mcmxciv"]);
    }

    #[test]
    fn a_nickname_is_one_short_line() {
        assert_eq!(tidy(" Stage\nleft ").as_deref(), Some("Stage left"));
        assert_eq!(tidy(" \t"), None);
        let long = tidy(&"é".repeat(60)).unwrap();
        assert_eq!(long.chars().count(), LONGEST);
    }
}
