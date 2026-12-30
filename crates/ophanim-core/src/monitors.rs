//! The monitors in a drawing, which can show what Seraphim does: what each is called, and the
//! proportions it can have.

use crate::drawing::{Drawing, Object, Shape};
use crate::geom::pt;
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

/// The proportions it can be given: a real monitor is only turned.
pub fn ratios(shape: &Shape) -> &'static [Ratio] {
    match shape {
        Shape::Screen { .. } => &size::RATIOS,
        Shape::Model(model) if model.kind().is_monitor() => &[size::LANDSCAPE, size::PORTRAIT],
        _ => &[],
    }
}

/// Those it has, if they're usual ones.
pub fn ratio(shape: &Shape) -> Option<Ratio> {
    match shape {
        Shape::Screen { .. } => {
            let b = shape.frame();
            Ratio::of(pt(b.width(), b.height()))
        }
        Shape::Model(model) => model.portrait().map(|is_upright| {
            if is_upright {
                size::PORTRAIT
            } else {
                size::LANDSCAPE
            }
        }),
        _ => None,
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
    }

    #[test]
    fn a_nickname_is_one_short_line() {
        assert_eq!(tidy(" Stage\nleft ").as_deref(), Some("Stage left"));
        assert_eq!(tidy(" \t"), None);
        let long = tidy(&"é".repeat(60)).unwrap();
        assert_eq!(long.chars().count(), LONGEST);
    }
}
