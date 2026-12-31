//! Things in the room that are made in a 3D program rather than in code: a GLB file each, in
//! `assets/models`, whose `README.md` says what's in one.

use std::sync::OnceLock;

use crate::form::Form;
use crate::form::glb::{Part, Rig};
use crate::mesh::Mesh;
use crate::model::Kind;

/// What a node's called that's a hoop: a thin sheet with nothing in it, which has its lines from
/// every side.
const HOOP: &str = "hoop";

/// One of them, once it's read.
#[derive(Debug)]
struct Made {
    rig: Rig,
    parts: Vec<(Part, Form)>,
}

impl Made {
    fn read(data: &[u8]) -> Option<Self> {
        let (rig, parts) = Rig::read(data).ok()?;
        let parts = parts.into_iter().map(|mut part| {
            let spots = std::mem::take(&mut part.spots);
            let form = Form::as_made(&spots, std::mem::take(&mut part.sides));
            (part, form)
        });
        Some(Self {
            parts: parts.collect(),
            rig,
        })
    }

    fn build(&self, mesh: &mut Mesh, at: f64) {
        let places = self.rig.at(at);
        for (part, form) in &self.parts {
            let place = part.place(&places);
            let is_hoop = part.name == HOOP;
            mesh.read_part(form, is_hoop, |spot| place.put(spot));
            for line in &part.lines {
                mesh.wire(line.map(|spot| place.put(spot)));
            }
        }
    }
}

/// Makes one of them, so many times through its animation: only the part of a time counts.
/// What isn't one of them makes nothing.
pub(crate) fn build(mesh: &mut Mesh, kind: Kind, times: f64) {
    static FAN: OnceLock<Option<Made>> = OnceLock::new();
    let (made, data): (_, &[u8]) = match kind {
        Kind::Fan => (&FAN, include_bytes!("../../../assets/models/fan.glb")),
        _ => return,
    };
    if let Some(made) = made.get_or_init(|| Made::read(data)) {
        made.build(mesh, times.rem_euclid(1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::View;

    fn fan(degrees: f64) -> Mesh {
        let mut mesh = Mesh::new(0.0);
        build(&mut mesh, Kind::Fan, degrees / 360.0);
        mesh
    }

    /// `play/fans.rs` counts on these: whoever changes the file sees here what they changed.
    #[test]
    fn the_fan_stands_and_turns_as_it_did_in_code() {
        let [from, to] = fan(0.0).extent();
        for (is, was) in from.into_iter().zip([-22.0, -19.0, 0.0]) {
            assert!((is - was).abs() < 0.01, "{from:?}");
        }
        for (is, was) in to.into_iter().zip([22.0, 19.0, 134.0]) {
            assert!((is - was).abs() < 0.01, "{to:?}");
        }
        // It has three blades, so a third of the way round it looks the same, and halfway to
        // there it doesn't.
        let long = |degrees: f64| {
            let (lines, _) = fan(degrees).seen(View::Front);
            let parts = lines.iter().flat_map(|line| line.windows(2));
            parts.map(|w| w[0].dist(w[1])).sum::<f64>()
        };
        assert!((long(0.0) - long(120.0)).abs() < 0.5);
        assert!((long(0.0) - long(480.0)).abs() < 0.5);
        assert!((long(0.0) - long(60.0)).abs() > 5.0);
        // The hoop shows from the side as well.
        assert!(!fan(0.0).rims().is_empty());
    }
}
