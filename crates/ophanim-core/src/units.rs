//! Lengths as people read them.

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
}
