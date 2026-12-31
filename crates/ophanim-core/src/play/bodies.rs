//! Bodies for the shaders, of those that Play bends or moves out of the pose they're drawn in.

use std::collections::HashMap;

use super::riding::Astride;
use super::*;
use crate::solid::{Layer, Solid};

impl Play {
    /// The bodies of all that isn't only somewhere else, as people, by who they are in the
    /// drawing as it's [posed](Self::posed).
    pub fn solids(&self) -> HashMap<ObjectId, Solid> {
        let mut solids = HashMap::new();
        for figure in self.figures.iter().flatten() {
            solids.extend(self.body(figure).map(|solid| (figure.seen_as, solid)));
        }
        let is_bent = !self.animals.is_empty()
            || !self.petted.is_empty()
            || self.figures.iter().flatten().any(|f| f.climbs().is_some());
        if !is_bent {
            return solids;
        }
        for o in self.moved().objects() {
            let Some(model) = o.shape.model().filter(|_| !self.is_away(o.id)) else {
                continue;
            };
            let solid = || Solid::of(model).placed(model);
            if let Some(animal) = self.animals.iter().find(|a| a.id == o.id) {
                if let Some(mut solid) = animal.solid(&o.shape) {
                    self.weave(animal, model.stands()[2], &mut solid);
                    solids.insert(o.id, solid);
                }
            } else if let Some(to) = self.petted(o.id) {
                let mut solid = solid();
                solid.bend(to);
                solids.insert(o.id, solid);
            } else if let Some(to) = self.rustles(o) {
                let mut solid = solid();
                solid.bend(to);
                solids.insert(o.id, solid);
            }
        }
        solids
    }

    /// Whether something falls, runs or flies too fast to be shown in a few poses a second.
    pub fn is_quick(&self) -> bool {
        /// Faster than people walk, metres a second.
        const QUICK: f32 = 3.0;
        if self.animals.iter().any(Animal::is_running) {
            return true;
        }
        let mut bodies = self.world.bodies.iter();
        bodies.any(|(_, b)| !b.is_sleeping() && b.linvel().length() > QUICK)
    }

    /// Someone who walks about.
    fn body(&self, figure: &Figure) -> Option<Solid> {
        let near = if self.ridden_by(figure).is_some() {
            // Across the bicycle, wherever they were drawn.
            self.near_of(figure)
        } else {
            self.depth(figure)
        } + self.swung(figure)[1];
        let size = figure.height * 1000.0;
        if figure.above.is_some() || figure.air > 0.0 || figure.leaving.is_some() {
            let Shape::Figure { lines } = self.drawn(figure)? else {
                return None;
            };
            let pieces = self.hides(figure).unwrap_or_default();
            // From above as thick as their head is high up, or as round as they're blown up.
            let half = size * if figure.air > 0.0 { 0.25 } else { 0.12 };
            return Some(Solid::flat(&lines, pieces, near, half));
        }
        let place = self.placed(figure)?;
        let using = figure.using.filter(|u| u.role.what == Use::Drive);
        let window = using.map(|u| self.rest(figure, u).up + walker::BELOW_WINDOW);
        let parts = figure.looks.parts().into_iter();
        let layers: Vec<Layer> = parts
            .map(|mut layer| {
                if let Some(up) = window.filter(|_| figure.looks.rests() > 0.6) {
                    layer.above(up);
                }
                let mut layer = layer.placed(&place, size);
                layer.nearer(near);
                layer
            })
            .collect();
        let (own, beside) = figure.looks.own_lines();
        let own = match window {
            Some(up) if figure.looks.rests() > 0.6 => walker::above(own, up),
            _ => own,
        };
        let [own, beside] = [own, beside].map(|mut lines| {
            for p in lines.iter_mut().flatten() {
                *p = place(*p);
            }
            lines
        });
        let astride = Astride::of(&layers).zip(self.ridden_by(figure));
        let own = match astride.and_then(|(a, id)| Some((a, self.bicycle_now(id)?))) {
            Some((astride, bicycle)) => astride.shown(&own, &bicycle.pieces()),
            None => own,
        };
        let mut solid = Solid::of_layers(&layers, own);
        solid.beside = beside;
        Some(solid)
    }

    /// How far from the wall someone is: as they're drawn, or as whoever is played.
    pub(super) fn depth(&self, figure: &Figure) -> f64 {
        let ids = [
            figure.id,
            self.figures[0].as_ref().and_then(|f| f.id),
            self.sitter,
        ];
        let drawn = ids.into_iter().flatten().find_map(|id| self.before.get(id));
        let model = drawn.and_then(|o| o.shape.model());
        model.map_or(0.0, |m| m.stands()[2])
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    #[test]
    fn whoever_moves_has_a_body_where_they_are() {
        let things = [
            ("person", 0.0),
            ("cat", 900.0),
            ("strelitzia", 2400.0),
            ("sitter", 4200.0),
        ];
        let (mut play, ids) = scene(&things, None);
        let right = Controls {
            across: 1.0,
            ..Controls::default()
        };
        for i in 0..240 {
            let controls = if i < 80 { right } else { Controls::default() };
            play.step([controls, Controls::default()], &Forces::default());
            if i % 20 != 0 {
                continue;
            }
            let (solids, posed) = (play.solids(), play.posed());
            assert!(solids.contains_key(&ids[0]) && solids.contains_key(&ids[1]));
            for (id, solid) in solids {
                let drawn = posed.get(id).unwrap().shape.bounds();
                let spots = solid.corners.iter();
                let body = Bounds::around(spots.map(|c| pt(c.at[0].into(), c.at[1].into())));
                let body = body.unwrap();
                for (a, b) in [(body.min, drawn.min), (body.max, drawn.max)] {
                    assert!(a.dist(b) < 30.0, "{id:?} {i}: {body:?} {drawn:?}");
                }
            }
        }
    }
}
