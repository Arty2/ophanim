//! How the things in the room are made: the edges and corners of their sides, and the lines that
//! a thing's own sides hide. What other things hide of it is in `scene.rs`.

use std::collections::HashMap;
use std::sync::Arc;

use crate::dash::Dash;
use crate::drawing::{Drawing, Object, ObjectId, Shape, Style};
use crate::geom::{Pt, pt};
use crate::mesh::apart;
use crate::model::Model;
use crate::scene::{Seen, cover};

/// How strong edges and hidden lines are, of 1: there are many, and they're not to be taken for
/// the thing's own lines.
pub const STRONG: f32 = 0.6;
/// How wide an edge is, and how large the dot at a corner is from its middle, of the thing's
/// line.
const EDGE: f64 = 0.35;
const DOT: f64 = 0.8;
/// The dots are never larger than this much of an edge, or they'd hide what's finely made.
const DOT_OF_EDGE: f64 = 0.15;

/// How the edges of a net are drawn, whatever the style.
pub fn edge(style: Style) -> Style {
    Style {
        dash: Dash::Solid,
        width: style.width * EDGE,
        ..style
    }
}

/// The edges and corners of a thing's sides that are seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Net {
    pub edges: Shape,
    pub corners: Vec<Pt>,
}

impl Net {
    /// Of something that's only drawn: of the pieces without hollows that it's made of.
    pub fn of(pieces: &[Vec<Pt>]) -> Self {
        let (lines, corners) = around(pieces);
        Self {
            edges: Shape::Figure { lines },
            corners,
        }
    }

    /// How long its edges are: half of them are longer.
    pub fn grain(&self) -> f64 {
        let lines = self.edges.lines();
        let ends = lines
            .iter()
            .filter_map(|l| Some(l.first()?.dist(*l.last()?)));
        let mut long: Vec<f64> = ends.collect();
        if long.is_empty() {
            return 0.0;
        }
        let half = long.len() / 2;
        *long.select_nth_unstable_by(half, f64::total_cmp).1
    }

    /// How large the dot at a corner is from its middle, for a line this wide, and at least
    /// `least` if there's room.
    pub fn dot(&self, width: f64, least: f64) -> f64 {
        (width * DOT).max(least).min(self.grain() * DOT_OF_EDGE)
    }

    /// Bent, as wind does with leaves.
    #[must_use]
    pub fn map(&self, to: impl Fn(Pt) -> Pt) -> Self {
        Self {
            corners: self.corners.iter().map(|p| to(*p)).collect(),
            edges: self.edges.map(to),
        }
    }
}

/// Every edge of these pieces once, and their corners.
fn around(pieces: &[Vec<Pt>]) -> (Vec<Vec<Pt>>, Vec<Pt>) {
    let rounded = |p: Pt| pt((p.x * 10.0).round(), (p.y * 10.0).round());
    let order = |a: &Pt, b: &Pt| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y));
    let mut edges: Vec<[Pt; 2]> = Vec::new();
    for piece in pieces {
        for (i, a) in piece.iter().enumerate() {
            let mut edge = [*a, piece[(i + 1) % piece.len()]];
            edge.sort_by(|a, b| order(&rounded(*a), &rounded(*b)));
            edges.push(edge);
        }
    }
    let key = |e: &[Pt; 2]| e.map(rounded);
    edges.sort_by(|a, b| {
        let ([a, b], [c, d]) = (key(a), key(b));
        order(&a, &c).then(order(&b, &d))
    });
    edges.dedup_by(|a, b| key(a) == key(b));
    let lines = edges.iter().map(|e| e.to_vec()).collect();
    (lines, apart(pieces.concat()))
}

/// The net of someone or something that's only drawn, with what's seen of the chair they're on.
fn drawn(model: &Model) -> (Vec<Vec<Pt>>, Vec<Pt>) {
    let pieces = model.pieces();
    let (mut lines, mut corners) = around(&pieces);
    let chair = model.emptied().and_then(|chair| {
        let (lines, corners) = chair.net()?;
        let corners = chair.placed(&[corners]).concat();
        Some((chair.placed(&lines), corners))
    });
    if let Some((edges, ends)) = chair {
        let edges = Shape::Figure { lines: edges };
        let person = Shape::Figure { lines: Vec::new() };
        let seen = |id, shape, pieces| Seen {
            id: ObjectId(id),
            shape,
            pieces,
            is_ghost: false,
            is_painted: true,
        };
        let covered = cover(&[seen(0, &edges, Vec::new()), seen(1, &person, pieces)]);
        let by = covered.get(&ObjectId(0));
        lines.extend(by.map_or(&edges, |by| &by.shown).lines());
        let is_seen = |p: &Pt| !by.is_some_and(|by| by.hides(*p));
        corners.extend(ends.into_iter().filter(is_seen));
    }
    (lines, corners)
}

/// Lines from a thing's foot.
type Lines = Arc<Vec<Vec<Pt>>>;

/// What's known of a thing, from its foot, once it was asked for.
#[derive(Debug)]
struct Known {
    model: Model,
    hidden: Option<Lines>,
    /// Edges and corners.
    net: Option<(Lines, Arc<Vec<Pt>>)>,
}

/// How each thing is made, kept while it only moves.
#[derive(Debug, Default)]
pub struct Topology {
    known: HashMap<ObjectId, Known>,
}

impl Topology {
    fn known(&mut self, id: ObjectId, model: &Model) -> &mut Known {
        let bare = model.bare();
        let new = |model| Known {
            model,
            hidden: None,
            net: None,
        };
        let known = self.known.entry(id).or_insert_with(|| new(bare.clone()));
        if known.model != bare || !known.model.is_eyed_as(&bare) {
            *known = new(bare);
        }
        known
    }

    /// The lines of an object that itself hides. `None` if there are none, as of people, who
    /// are only drawn.
    pub fn hidden(&mut self, o: &Object) -> Option<Shape> {
        let model = o.shape.model()?;
        let known = self.known(o.id, model);
        let of = &known.model;
        let lines = known.hidden.get_or_insert_with(|| Arc::new(of.hidden()));
        (!lines.is_empty()).then(|| Shape::Figure {
            lines: model.placed(lines),
        })
    }

    /// The edges and corners of an object's sides, or of the pieces it's drawn with. `None` for
    /// what's drawn by hand.
    pub fn net(&mut self, o: &Object) -> Option<Net> {
        let model = o.shape.model()?;
        let known = self.known(o.id, model);
        let of = &known.model;
        let (edges, corners) = known.net.get_or_insert_with(|| {
            let net = of.net().unwrap_or_else(|| drawn(of));
            (Arc::new(net.0), Arc::new(net.1))
        });
        Some(Net {
            edges: Shape::Figure {
                lines: model.placed(edges),
            },
            corners: model.placed(std::slice::from_ref(corners)).concat(),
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

/// Puts each net right after what it's of, so that what's before that hides it too.
pub fn add_nets<'a>(seen: &mut Vec<Seen<'a>>, nets: &'a HashMap<ObjectId, Net>) {
    let mut all = Vec::with_capacity(seen.len() + nets.len());
    for one in seen.drain(..) {
        let id = one.id;
        all.push(one);
        all.extend(nets.get(&id).map(|net| Seen {
            id: net_of(id),
            shape: &net.edges,
            pieces: Vec::new(),
            is_ghost: false,
            // As its corners are hidden too.
            is_painted: true,
        }));
    }
    *seen = all;
}

/// The number of an object's net: no object has one as large.
pub fn net_of(id: ObjectId) -> ObjectId {
    ObjectId((u64::MAX / 4).wrapping_add(id.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Rgb;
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
        Topology::default().hidden(drawing.get(id)?)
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
    fn all_in_the_room_have_a_net_that_goes_along_with_them() {
        let net = |kind, x| {
            let mut drawing = Drawing::default();
            let shape = Shape::Model(Model::new(kind, View::Front, pt(x, 0.0), 0));
            let id = drawing.add(STYLE, shape);
            Topology::default().net(drawing.get(id)?)
        };
        for kind in [Kind::Table, Kind::Person, Kind::Tree, Kind::Strelitzia] {
            let (here, there) = (net(kind, 0.0).unwrap(), net(kind, 3000.0).unwrap());
            assert!(here.corners.len() > 4, "{kind:?}");
            let by = there.corners[0] - here.corners[0];
            assert!((by.x - 3000.0).abs() < 1e-6, "{kind:?} {by:?}");
        }
    }

    #[test]
    fn someone_who_sits_has_the_net_of_their_chair() {
        let model = Model::new(Kind::Sitting, View::Isometric, Pt::default(), 0);
        let alone = around(&model.pieces());
        assert!(drawn(&model).1.len() > alone.1.len() + 10);
    }

    #[test]
    fn dots_are_small_on_what_is_finely_made() {
        let net = |s: f64| Net::of(&[vec![pt(0.0, 0.0), pt(s, 0.0), pt(s, s), pt(0.0, s)]]);
        assert!((net(900.0).dot(5.0, 0.0) - 4.0).abs() < 1e-9);
        assert!(net(10.0).dot(5.0, 3.0) < 2.0);
    }

    #[test]
    fn pieces_that_meet_have_their_edge_once() {
        let square = |x: f64| vec![pt(x, 0.0), pt(x + 9.0, 0.0), pt(x + 9.0, 9.0), pt(x, 9.0)];
        let net = Net::of(&[square(0.0), square(9.0)]);
        assert_eq!((net.edges.lines().len(), net.corners.len()), (7, 6));
    }

    #[test]
    fn one_that_moves_keeps_them_and_one_that_turns_does_not() {
        let mut drawing = Drawing::default();
        let shape = Shape::Model(Model::new(Kind::Table, View::Front, pt(0.0, 0.0), 0));
        let id = drawing.add(STYLE, shape);
        let mut topology = Topology::default();
        topology.hidden(drawing.get(id).unwrap());
        let was = Arc::clone(topology.known[&id].hidden.as_ref().unwrap());
        let mut o = Object::clone(drawing.get(id).unwrap());
        o.shape = Shape::Model(Model::new(Kind::Table, View::Front, pt(500.0, 0.0), 0));
        topology.hidden(&o);
        assert!(Arc::ptr_eq(
            &was,
            topology.known[&id].hidden.as_ref().unwrap()
        ));
        o.shape = Shape::Model(Model::new(Kind::Table, View::Left, pt(500.0, 0.0), 0));
        topology.hidden(&o);
        assert!(!Arc::ptr_eq(
            &was,
            topology.known[&id].hidden.as_ref().unwrap()
        ));
        topology.tidy(&Drawing::default());
        assert!(topology.known.is_empty());
    }
}
