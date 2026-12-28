//! The hidden lines of the things in the room: the edges that a thing's own sides are before.
//! What other things hide of it is in `scene.rs`.

use std::collections::HashMap;
use std::sync::Arc;

use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::geom::Pt;
use crate::model::Model;

/// How strong hidden lines are, of 1: there are many, and they're not to be taken for those
/// that are seen.
pub const STRONG: f32 = 0.6;

/// Lines from a thing's foot.
type Lines = Arc<Vec<Vec<Pt>>>;

/// The hidden lines of each thing, kept while it only moves.
#[derive(Debug, Default)]
pub struct Topology {
    known: HashMap<ObjectId, (Model, Lines)>,
}

impl Topology {
    /// The lines of an object that itself hides. `None` if there are none, as of people, who
    /// are only drawn.
    pub fn of(&mut self, o: &Object) -> Option<Shape> {
        let model = o.shape.model()?;
        let bare = model.bare();
        let known = self.known.get(&o.id);
        let lines = match known.filter(|(was, _)| *was == bare && was.is_eyed_as(&bare)) {
            Some((_, lines)) => Arc::clone(lines),
            None => {
                let lines = Arc::new(bare.hidden());
                self.known.insert(o.id, (bare, Arc::clone(&lines)));
                lines
            }
        };
        (!lines.is_empty()).then(|| Shape::Figure {
            lines: model.placed(&lines),
        })
    }

    /// Forgets what isn't in the drawing any more.
    pub fn tidy(&mut self, drawing: &Drawing) {
        self.known.retain(|id, _| drawing.get(*id).is_some());
    }

    /// Forgets everything, as it isn't shown.
    pub fn rest(&mut self) {
        self.known.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{Rgb, Style};
    use crate::geom::pt;
    use crate::mesh::View;
    use crate::model::Kind;

    const STYLE: Style = Style {
        color: Rgb::WHITE,
        width: 5.0,
        dash: crate::dash::Dash::Solid,
        heads: crate::heads::Heads::None,
    };

    fn hidden(kind: Kind, view: View, x: f64) -> Option<Shape> {
        let mut drawing = Drawing::default();
        let shape = Shape::Model(Model::new(kind, view, pt(x, 0.0), 0));
        let id = drawing.add(STYLE, shape);
        Topology::default().of(drawing.get(id)?)
    }

    #[test]
    fn a_table_has_hidden_lines_and_a_person_has_none() {
        let table = hidden(Kind::Table, View::Isometric, 0.0).unwrap();
        assert!(!table.lines().is_empty());
        assert_eq!(hidden(Kind::Person, View::Front, 0.0), None);
        assert_eq!(hidden(Kind::Door, View::Above, 0.0), None);
    }

    #[test]
    fn they_stay_within_the_thing_wherever_it_is() {
        for x in [0.0, 3000.0] {
            let model = Model::new(Kind::Table, View::Front, pt(x, 0.0), 0);
            let around = Shape::Model(model).drawn();
            let lines = hidden(Kind::Table, View::Front, x).unwrap().drawn();
            assert!(around.union(lines) == around, "{around:?} {lines:?}");
        }
    }

    #[test]
    fn one_that_moves_keeps_them_and_one_that_turns_does_not() {
        let mut drawing = Drawing::default();
        let shape = Shape::Model(Model::new(Kind::Table, View::Front, pt(0.0, 0.0), 0));
        let id = drawing.add(STYLE, shape);
        let mut topology = Topology::default();
        topology.of(drawing.get(id).unwrap());
        let was = Arc::clone(&topology.known[&id].1);
        let mut o = Object::clone(drawing.get(id).unwrap());
        o.shape = Shape::Model(Model::new(Kind::Table, View::Front, pt(500.0, 0.0), 0));
        topology.of(&o);
        assert!(Arc::ptr_eq(&was, &topology.known[&id].1));
        o.shape = Shape::Model(Model::new(Kind::Table, View::Left, pt(500.0, 0.0), 0));
        topology.of(&o);
        assert!(!Arc::ptr_eq(&was, &topology.known[&id].1));
        topology.tidy(&Drawing::default());
        assert!(topology.known.is_empty());
    }
}
