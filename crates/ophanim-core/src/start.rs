//! What a new drawing begins with: two people at their real size, and a few things around them.

use crate::board::Board;
use crate::catalog::THINGS;
use crate::drawing::{Drawing, Shape};
use crate::file::Document;
use crate::geom::pt;
use crate::mesh::View;
use crate::model::Kind;

/// What stands where: millimetres from the left end of the floor, and from the wall. Those
/// nearest to the wall come first.
const SCENE: [(Kind, f64, f64); 7] = [
    (Kind::Fan, 300.0, 500.0),
    (Kind::Strelitzia, 1760.0, 500.0),
    (Kind::Easel, 4550.0, 550.0),
    (Kind::Sitting, 2450.0, 1130.0),
    (Kind::Ball, 1540.0, 1500.0),
    (Kind::Cat, 3300.0, 1600.0),
    (Kind::Person, 4150.0, 1500.0),
];

/// How far the easel is turned to who stands before it, degrees: its side is seen too.
const EASEL: f64 = 40.0;

/// Someone sits by a plant that a fan blows at, with a ball before its pot, and looks at
/// someone who stands before an easel. A cat is between them.
pub fn scene() -> Document {
    let style = Board::default().style;
    let mut drawing = Drawing::default();
    for (kind, x, from_wall) in SCENE {
        let thing = THINGS.iter().find(|t| t.kind() == Some(kind));
        let placed = thing.map(|t| t.placed_as(pt(x, 0.0), None, 0, View::Front));
        for (shape, traits) in placed.into_iter().flatten() {
            let turn = if kind == Kind::Easel { EASEL } else { 0.0 };
            let shape = match shape {
                Shape::Model(model) => Shape::Model(model.spun(turn).put_from_wall(from_wall)),
                flat => flat,
            };
            drawing.add_with(style, shape, traits);
        }
    }
    Document {
        versions: vec![drawing],
        ..Document::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_drawing_has_its_things_and_nothing_to_save() {
        let mut board = Board::default();
        board.replace(scene());
        assert!(!board.is_unsaved());
        let kinds = |b: &Board| -> Vec<Kind> {
            let objects = b.drawing().objects().iter();
            objects
                .filter_map(|o| Some(o.shape.model()?.kind()))
                .collect()
        };
        assert_eq!(kinds(&board), SCENE.map(|(kind, ..)| kind));
        // Everyone is on the floor from its left end on.
        for o in board.drawing().objects() {
            let b = o.shape.bounds();
            assert!(b.min.x >= 0.0 && b.max.x < 5200.0, "{b:?}");
            assert!(b.max.y.abs() < 1.0, "{b:?}");
        }
        board.set_plan(true);
        assert!(!board.is_unsaved());
    }
}
