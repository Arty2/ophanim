//! The room turns, or tips over, as it's looked at from elsewhere.
//!
//! From the front to the left, back or right it turns about its middle by quarters, the short way
//! round. Between the front and above, the wall gets lower as the floor opens out before it.
//! Halfway, what's seen from the one side becomes what's seen from the other. Between others
//! that have no such way, as the isometric one, each thing glides to its new place.

use std::f64::consts::FRAC_PI_2;

use crate::body::eased;
use crate::drawing::{Drawing, Shape};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View as Side;
use crate::view::View;

/// How long it takes, seconds: enough to see what goes where.
const TAKES: f64 = 0.8;
/// The farthest something is turned away before its other side is seen, radians.
const EDGE_ON: f64 = FRAC_PI_2 - 2e-3;

/// The view on its way.
#[derive(Debug, Clone, Copy)]
pub struct Tipping {
    from: (Side, View),
    to: (Side, View),
    way: Way,
    /// What it turns about on the floor.
    middle: Pt,
    since: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// By so many quarters: to the left it's more than none.
    Turns(f64),
    /// From the front down to above, or back up.
    Tips,
    Glides,
}

impl Tipping {
    /// From one side to another of what's in `room`.
    pub fn new(from: (Side, View), to: (Side, View), room: &Drawing) -> Self {
        let has_turned = from.1.quarters() != to.1.quarters();
        let way = match (from.0, to.0) {
            _ if has_turned => Way::Glides,
            (a, b) if a.is_level() && b.is_level() => {
                let quarters = ((b.round() - a.round()) / 90.0).rem_euclid(4.0);
                Way::Turns(if quarters > 2.0 {
                    quarters - 4.0
                } else {
                    quarters
                })
            }
            (Side::Front, Side::Above) | (Side::Above, Side::Front) => Way::Tips,
            _ => Way::Glides,
        };
        let feet = room
            .objects()
            .iter()
            .filter_map(|o| Some(o.shape.model()?.at()));
        let around = Bounds::around(feet.map(|[x, y, _]| pt(x, y)));
        Self {
            from,
            to,
            way,
            middle: around.map(|b| b.center()).unwrap_or_default(),
            since: 0.0,
        }
    }

    pub fn advance(&mut self, dt: f64) {
        self.since += dt.max(0.0);
    }

    /// Where it goes.
    pub fn to(&self) -> (Side, View) {
        self.to
    }

    pub fn is_over(&self) -> bool {
        self.since >= TAKES
    }

    /// The side the room is seen from by now.
    pub fn side(&self) -> Side {
        self.now().0
    }

    fn now(&self) -> (Side, View) {
        if self.part() < 0.5 {
            self.from
        } else {
            self.to
        }
    }

    fn part(&self) -> f64 {
        eased(self.since / TAKES)
    }

    /// How much it's between the two sides, 1 in the middle and none at either.
    pub fn between(&self) -> f64 {
        1.0 - (2.0 * self.part() - 1.0).abs()
    }

    /// How far it's turned or tipped away from the side it's seen from now, radians.
    fn angle(&self) -> f64 {
        let all = match self.way {
            Way::Turns(quarters) => quarters * FRAC_PI_2,
            Way::Tips if self.to.0 == Side::Above => FRAC_PI_2,
            Way::Tips => -FRAC_PI_2,
            Way::Glides => 0.0,
        };
        let part = self.part();
        let angle = all * if part < 0.5 { part } else { part - 1.0 };
        // Never quite edge on: nothing could be found back from there.
        angle.clamp(-EDGE_ON, EDGE_ON)
    }

    /// What it turns about, or the line where wall and floor meet, on this side.
    fn pivot(&self, side: Side) -> Pt {
        match self.way {
            Way::Tips => pt(self.from.1.origin.x, 0.0),
            _ => side.see([self.middle.x, self.middle.y, 0.0]).0,
        }
    }

    /// The view now. What it turns about goes straight from where it's on screen before to
    /// where it's after.
    pub fn view(&self) -> View {
        let (side, view) = self.now();
        let cos = self.angle().cos();
        let size = match self.way {
            Way::Turns(_) => [cos, 1.0],
            Way::Tips => [1.0, cos],
            Way::Glides => return view,
        };
        let [a, b] = [self.from, self.to].map(|(side, v)| v.to_screen(self.pivot(side)));
        view.squeezed(size, self.pivot(side), a.lerp(b, self.part()))
    }

    /// The drawing as it's seen on the way, each thing where it stands in the room.
    pub fn tipped(&self, drawing: &Drawing) -> Drawing {
        let (side, view) = self.now();
        let mut tipped = drawing.clone();
        // The view squeezes it, so here it's as far as it would be without.
        let by = self.angle().tan();
        let near = side.see([self.middle.x, self.middle.y, 0.0]).1;
        tipped.repose(|o| {
            let model = o.shape.model()?;
            let off = match self.way {
                Way::Turns(_) => pt((model.nearness() - near) * by, 0.0),
                // From the front, what stands before the wall comes down with the floor under it.
                Way::Tips if side == Side::Front => pt(0.0, model.nearness() * by.abs()),
                Way::Tips => return None,
                Way::Glides => {
                    let foot = |(side, view): (Side, View)| view.to_screen(side.see(model.at()).0);
                    let now = foot(self.from).lerp(foot(self.to), self.part());
                    view.to_world(now) - model.foot()
                }
            };
            let shape = Shape::Model(model.map(|p| p + off));
            Some((shape, o.traits, o.paint.clone()))
        });
        // Notes stay where they are on what they're on.
        tipped.take_notes_along(drawing, true);
        tipped
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use super::*;
    use crate::drawing::{Object, ObjectId};
    use crate::start;

    #[test]
    fn each_thing_stands_on_the_same_spot_as_the_views_change() {
        let front = start::scene().versions.remove(0);
        let seen: HashMap<Side, Drawing> = Side::ALL
            .into_iter()
            .map(|side| {
                let mut drawing = front.clone();
                drawing.aim(side);
                (side, drawing)
            })
            .collect();
        let at = |side: Side| {
            let mut view = View::default();
            view.origin = pt(
                if side == Side::Above {
                    0.0
                } else {
                    -40.0 * side.round()
                },
                1800.0,
            );
            (side, view)
        };
        for (a, b) in Side::ALL
            .into_iter()
            .flat_map(|a| Side::ALL.map(|b| (a, b)))
        {
            if a == b {
                continue;
            }
            let mut tipping = Tipping::new(at(a), at(b), &front);
            let feet = |t: &Tipping| -> HashMap<ObjectId, Pt> {
                let drawing = t.tipped(&seen[&t.side()]);
                let view = t.view();
                let foot = |o: &Arc<Object>| {
                    let model = o.shape.model()?;
                    Some((o.id, view.to_screen(model.foot())))
                };
                drawing.objects().iter().filter_map(foot).collect()
            };
            assert_eq!(tipping.side(), a);
            let mut was = feet(&tipping);
            while !tipping.is_over() {
                tipping.advance(1.0 / 240.0);
                let now = feet(&tipping);
                assert_eq!(was.len(), now.len());
                for (id, p) in &was {
                    let q = &now[id];
                    assert!(p.dist(*q) < 60.0, "{a:?} to {b:?}: {p:?} {q:?}");
                }
                was = now;
            }
            assert_eq!(tipping.side(), b);
            let (end, to) = (tipping.view(), at(b).1);
            let p = pt(300.0, 700.0);
            assert!(end.to_screen(p).dist(to.to_screen(p)) < 1e-6);
            assert!(end.to_world(end.to_screen(p)).dist(p) < 1e-6);
        }
    }

    #[test]
    fn notes_stay_on_what_they_are_on() {
        let mut front = start::scene().versions.remove(0);
        let host = front.objects().iter().find(|o| {
            let model = o.shape.model();
            model.is_some_and(|m| m.nearness() > 300.0)
        });
        let host = std::sync::Arc::clone(host.unwrap());
        let style = host.style;
        let note = front.add(
            style,
            crate::drawing::Shape::Note {
                text: String::new(),
                at: host.shape.bounds().center(),
                on: Some(host.id),
                side: Default::default(),
            },
        );
        let mut above = front.clone();
        above.aim(Side::Above);
        let view = View::default();
        let mut tipping = Tipping::new((Side::Front, view), (Side::Above, view), &front);
        while !tipping.is_over() {
            tipping.advance(1.0 / 30.0);
            let seen = tipping.tipped(if tipping.side() == Side::Front {
                &front
            } else {
                &above
            });
            let around = |id| seen.get(id).unwrap().shape.bounds();
            assert!(around(host.id).meets(&around(note), 0.0));
        }
    }

    #[test]
    fn it_turns_the_short_way_round() {
        let room = Drawing::default();
        let way =
            |a: Side, b: Side| Tipping::new((a, View::default()), (b, View::default()), &room).way;
        assert_eq!(way(Side::Front, Side::Left), Way::Turns(1.0));
        assert_eq!(way(Side::Front, Side::Right), Way::Turns(-1.0));
        assert_eq!(way(Side::Right, Side::Front), Way::Turns(1.0));
        assert_eq!(way(Side::Left, Side::Right), Way::Turns(2.0));
        assert_eq!(way(Side::Front, Side::Above), Way::Tips);
        assert_eq!(way(Side::Isometric, Side::Above), Way::Glides);
    }
}
