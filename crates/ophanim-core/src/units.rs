//! Lengths and areas as people read and type them.

use serde::{Deserialize, Serialize};

pub(crate) const MM_PER_INCH: f64 = 25.4;
const INCHES_PER_FOOT: f64 = 12.0;
/// Inches are written to the nearest of these parts, as on a tape measure.
const INCH_PARTS: u64 = 8;
const MM2_PER_M2: f64 = 1e6;
const MM2_PER_FT2: f64 = 92_903.04;
/// The longest length that can be typed, millimetres: 100 m.
pub(crate) const LONGEST: f64 = 100_000.0;

/// The unit sizes are written in, and typed in where none is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// Whole millimetres, as on a construction drawing.
    #[default]
    Mm,
    Cm,
    M,
    /// Feet and inches.
    Feet,
}

impl Unit {
    /// The next one round.
    pub fn next(self) -> Self {
        match self {
            Self::Mm => Self::Cm,
            Self::Cm => Self::M,
            Self::M => Self::Feet,
            Self::Feet => Self::Mm,
        }
    }

    /// A length as written beside a line: `2400`, `240`, `2.4`, `7' 10 1/2"`.
    pub fn text(self, mm: f64) -> String {
        match self {
            Self::Mm => format!("{mm:.0}"),
            Self::Cm => trimmed(format!("{:.1}", mm / 10.0)),
            Self::M => format!("{:.2}", mm / 1000.0),
            Self::Feet => feet(mm),
        }
    }

    /// A place, which may be before where it's measured from: `-240`.
    pub fn signed(self, mm: f64) -> String {
        let text = self.text(mm.abs());
        let is_none = !text.contains(|c: char| ('1'..='9').contains(&c));
        if mm < 0.0 && !is_none {
            format!("-{text}")
        } else {
            text
        }
    }

    /// A place typed: [`Self::parse_from_none`], or that before where it's measured from.
    pub fn parse_signed(self, text: &str) -> Option<f64> {
        let text = text.trim().trim_start_matches('\'');
        match text.strip_prefix(['-', '−']) {
            Some(text) => self.parse_from_none(text).map(|mm| -mm),
            None => self.parse_from_none(text),
        }
    }

    /// An area, with its unit: `1.89 m²`.
    pub fn area(self, mm2: f64) -> String {
        if self == Self::Feet {
            return format!("{:.1} ft²", mm2 / MM2_PER_FT2);
        }
        let m2 = mm2 / MM2_PER_M2;
        if m2 < 0.1 {
            format!("{:.0} cm²", mm2 / 100.0)
        } else {
            format!("{m2:.2} m²")
        }
    }

    /// A length typed: in this unit, or one of its own (`2.4m`, `240 cm`, `7' 10 1/2"`), with
    /// a point or a comma. `None` if it isn't one, or is nothing or too long.
    pub fn parse(self, text: &str) -> Option<f64> {
        self.parse_from_none(text).filter(|mm| *mm > 0.0)
    }

    /// A length typed that may be nothing: `0`.
    pub fn parse_from_none(self, text: &str) -> Option<f64> {
        let text = text.trim().to_lowercase().replace(',', ".");
        let mm = if text.contains(['\'', '"', '′', '″']) {
            parse_feet(&text)?
        } else {
            let (number, unit) = [
                ("mm", 1.0),
                ("cm", 10.0),
                ("ft", MM_PER_INCH * INCHES_PER_FOOT),
                ("in", MM_PER_INCH),
                ("m", 1000.0),
            ]
            .into_iter()
            .find_map(|(u, mm)| Some((text.strip_suffix(u)?, mm)))
            .unwrap_or((
                &text,
                match self {
                    Self::Mm => 1.0,
                    Self::Cm => 10.0,
                    Self::M => 1000.0,
                    Self::Feet => MM_PER_INCH * INCHES_PER_FOOT,
                },
            ));
            number.trim().parse::<f64>().ok()? * unit
        };
        (0.0..=LONGEST).contains(&mm).then_some(mm)
    }
}

fn trimmed(text: String) -> String {
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}

fn feet(mm: f64) -> String {
    let parts = (mm / MM_PER_INCH * INCH_PARTS as f64).round().max(0.0) as u64;
    let (whole, part) = (parts / INCH_PARTS, parts % INCH_PARTS);
    let (feet, inches) = (whole / 12, whole % 12);
    let mut text = if feet > 0 {
        format!("{feet}' {inches}")
    } else {
        inches.to_string()
    };
    if part > 0 {
        // 2/8 is written 1/4.
        let by = 1 << part.trailing_zeros().min(INCH_PARTS.trailing_zeros());
        text += &format!(" {}/{}", part / by, INCH_PARTS / by);
    }
    text + "\""
}

/// `7' 10 1/2"`, or either part alone.
fn parse_feet(text: &str) -> Option<f64> {
    let text = text.replace('′', "'").replace('″', "\"");
    let (feet, inches) = match text.split_once('\'') {
        Some((feet, inches)) => (feet.trim().parse::<f64>().ok()?, inches),
        None => (0.0, text.as_str()),
    };
    let mut sum = 0.0;
    // `5'-3"` is how it's often written.
    let inches = inches.trim().trim_start_matches(['-', '–']);
    if feet < 0.0 || inches.contains('-') {
        return None;
    }
    for part in inches.trim_end_matches('"').split_whitespace() {
        sum += match part.split_once('/') {
            Some((a, b)) => a.parse::<f64>().ok()? / b.parse::<f64>().ok()?,
            None => part.parse::<f64>().ok()?,
        };
    }
    Some((feet * INCHES_PER_FOOT + sum) * MM_PER_INCH)
}

/// A diagonal in whole inches, as screens are sold by: `55"`.
pub fn inches(mm: f64) -> String {
    format!("{:.0}\"", mm / MM_PER_INCH)
}

/// A length in metric: `35 mm`, `12.5 cm`, `2.40 m`.
pub fn metric(mm: f64) -> String {
    // Cut-offs a little early, so nothing rounds up to `100.0 cm` or `100 mm`.
    if mm < 99.5 {
        format!("{mm:.0} mm")
    } else if mm < 999.5 {
        format!("{:.1} cm", mm / 10.0)
    } else {
        format!("{:.2} m", mm / 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_use_the_unit_that_fits() {
        assert_eq!(metric(35.2), "35 mm");
        assert_eq!(metric(99.7), "10.0 cm");
        assert_eq!(metric(125.0), "12.5 cm");
        assert_eq!(metric(999.8), "1.00 m");
        assert_eq!(metric(11_130.0), "11.13 m");
    }

    #[test]
    fn feet_and_inches_may_have_a_dash_between_them() {
        let inches = |text| {
            Unit::Mm
                .parse(text)
                .map(|mm| (mm / MM_PER_INCH * 1e6).round() / 1e6)
        };
        assert_eq!(inches("5'-3\""), Some(63.0));
        assert_eq!(inches("7'-10 1/2\""), Some(94.5));
        assert_eq!(inches("5' -3 -2\""), None);
    }

    #[test]
    fn what_is_written_reads_back() {
        for (unit, text) in [
            (Unit::Mm, "2400"),
            (Unit::Cm, "240"),
            (Unit::M, "2.40"),
            (Unit::Feet, "7' 10 1/2\""),
        ] {
            assert_eq!(unit.text(2400.3), text);
            let back = unit.parse(text).unwrap();
            assert!((back - 2400.3).abs() < 2.0, "{text} {back}");
        }
        assert_eq!(Unit::Feet.text(304.8), "1' 0\"");
        assert_eq!(Unit::Feet.text(6.35), "0 1/4\"");
        assert!((Unit::Feet.parse("6").unwrap() - 1828.8).abs() < 1e-6);
        assert!((Unit::Mm.parse("3/4\"").unwrap() - 19.05).abs() < 1e-6);
        for bad in ["1/0\"", "'", "\"", "x'"] {
            assert_eq!(Unit::Mm.parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn areas_have_their_unit() {
        assert_eq!(Unit::Mm.area(1.89e6), "1.89 m²");
        assert_eq!(Unit::M.area(2500.0), "25 cm²");
        assert_eq!(Unit::Feet.area(MM2_PER_FT2 * 10.0), "10.0 ft²");
    }
}
