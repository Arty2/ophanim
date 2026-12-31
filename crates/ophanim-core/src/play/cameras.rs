//! What plays, looked at from another side of the room than the one it moves across: everyone's
//! joints are in the room, and the drawing from there is made out of them.

use std::collections::HashMap;

use super::riding::Astride;
use super::*;
use crate::beast;
use crate::eye::Depth;
use crate::mesh::View;
use crate::sight::Sight;
use crate::solid::{Layer, Solid};

/// How far one must look away for the back of a chair to be before them, of 1.
const LOOKS_AWAY: f64 = 0.35;

/// The room as it's seen from elsewhere while it plays.
#[derive(Debug, Clone, Default)]
pub struct Elsewhere {
    pub drawing: Drawing,
    /// What everyone who moves is made of, the farthest first.
    layers: HashMap<ObjectId, Vec<Layer>>,
    /// How near those are that are only lines from there, as they move or open.
    near: HashMap<ObjectId, f64>,
    /// What those hide who have no layers, where that isn't what their shape does.
    pieces: HashMap<ObjectId, Vec<Vec<Pt>>>,
}

/// Someone, or an animal, as they're seen from there.
struct Moving {
    lines: Vec<Vec<Pt>>,
    layers: Vec<Layer>,
    near: f64,
    /// They're behind what they're on.
    is_behind: bool,
}

impl Elsewhere {
    /// What someone or an animal hides; `None` for what hides what its shape does.
    pub fn pieces(&self, id: ObjectId) -> Option<Vec<Vec<Pt>>> {
        if let Some(pieces) = self.pieces.get(&id) {
            return Some(pieces.clone());
        }
        let layers = self.layers.get(&id)?.iter();
        Some(layers.flat_map(|l| l.pieces.iter().cloned()).collect())
    }

    /// The bodies of those who move, for the shaders.
    pub fn solids(&self) -> HashMap<ObjectId, Solid> {
        let solids = self.layers.iter().filter_map(|(id, layers)| {
            let lines = self.drawing.get(*id)?.shape.lines();
            Some((*id, Solid::of_layers(layers, lines)))
        });
        solids.collect()
    }

    /// The one of that name if it's only lines from there, and how near it is.
    pub(crate) fn lined(&self, id: ObjectId) -> Option<(&Object, f64)> {
        Some((self.drawing.get(id)?, *self.near.get(&id)?))
    }
}

impl Play {
    /// The side it's played on: things move across that, whoever looks.
    pub fn view(&self) -> View {
        self.before.view()
    }

    /// Where the middle of a player is in the room, millimetres.
    pub fn spot_of(&self, player: usize) -> Option<[f64; 3]> {
        let figure = self.figures.get(player)?.as_ref()?;
        let at = to_mm(self.world.bodies.get(figure.body)?.translation());
        let near = if self.is_plan {
            figure.height() * 500.0
        } else {
            self.near_of(figure)
        };
        Some(self.view().unsee(at, near))
    }

    /// Where someone or something is in the room, to go along with it.
    pub fn spot_of_thing(&self, id: ObjectId) -> Option<[f64; 3]> {
        let mut figures = self.figures.iter().flatten();
        if let Some(figure) = figures.find(|f| f.seen_as == id) {
            let at = to_mm(self.world.bodies.get(figure.body)?.translation());
            let near = if self.is_plan {
                figure.height() * 500.0
            } else {
                self.near_of(figure)
            };
            return Some(self.view().unsee(at, near));
        }
        let o = self.one_moved(id)?;
        let at = o.shape.bounds().center();
        Some(self.view().unsee(at, self.near_now(id).unwrap_or_default()))
    }

    /// The words that are heard, where they're seen from there.
    pub fn words_from(&self, view: View, eye: Option<Eye>) -> Vec<(ObjectId, Said)> {
        let mut words = self.words();
        let eye = eye.and_then(|eye| eye.recedes(view));
        if view == self.view() && eye.is_none() {
            return words;
        }
        for (id, said) in &mut words {
            let (at, near) = self.seen_at(view, said.at, self.near_now(*id).unwrap_or_default());
            said.at = eye.map_or(at, |eye| eye.sees(at, near));
            said.size *= eye.map_or(1.0, |eye| eye.shrinks(near));
        }
        words
    }

    /// How near something is now, on the side it's played on; `None` for what's flat.
    pub(super) fn near_now(&self, id: ObjectId) -> Option<f64> {
        let figure = self.figures.iter().flatten().find(|f| f.seen_as == id);
        let figure = figure.map(|f| self.near_of(f));
        let held = || self.held().find(|(held, _)| *held == id).map(|(_, n)| n);
        let model = |o: &Object| Some(o.shape.model()?.stands()[2]);
        let perched = || {
            let animal = self.animals.iter().find(|a| a.id == id)?;
            model(self.perch(animal)?)
        };
        let own = || model(self.before.get(id)?);
        figure.or_else(held).or_else(perched).or_else(own)
    }

    /// What an animal is up on.
    fn perch(&self, animal: &Animal) -> Option<&Object> {
        let body = animal.perched()?;
        let used = self.uses.iter().find(|(_, b, ..)| *b == body);
        let moved = || self.movers.iter().find(|m| m.body == body).map(|m| m.id);
        self.before.get(used.map(|(id, ..)| *id).or_else(moved)?)
    }

    /// As it's [posed](Self::posed), in a room that gets smaller towards its back. The eye it's
    /// [looked at](Self::look_from) with must be none then. `was` is how it was seen last.
    pub fn receded(&self, eye: Eye, was: &Elsewhere) -> Elsewhere {
        let own = self.view();
        let mut drawing = self.posed();
        let held: HashMap<_, _> = self.held().collect();
        let mut near = HashMap::new();
        let mut pieces = HashMap::new();
        drawing.repose(|o| {
            let at = self.near_now(o.id);
            if let Some(model) = o.shape.model() {
                let brought = model.clone().brought(own, *held.get(&o.id)?);
                return Some((Shape::Model(brought), o.traits, o.paint.clone()));
            }
            let painted = || self.painted_near(o.id, &self.before);
            let at = at
                .or_else(painted)
                .unwrap_or_else(|| Depth::near_of(o, own));
            near.insert(o.id, at);
            let to = |p| eye.sees(p, at);
            Some((o.shape.map(to), o.traits, o.painted(to)))
        });
        for o in drawing.objects() {
            let Some(mut own) = self.pieces(o.id) else {
                continue;
            };
            let at = self.near_now(o.id).unwrap_or_default();
            own.iter_mut().flatten().for_each(|p| *p = eye.sees(*p, at));
            pieces.insert(o.id, own);
        }
        drawing.replace_each(|o| seen_as(o, Some(eye), was));
        for figure in self.figures.iter().flatten() {
            if let Some((on, mut astride)) = self.astride(figure) {
                let at = self.near_now(on).unwrap_or_default();
                let far = astride.far.iter_mut().flatten();
                far.for_each(|p| *p = eye.sees(*p, at));
                let mut bicycle = drawing.get(on).map_or_else(Vec::new, |o| o.shape.pieces());
                bicycle.extend(astride.far);
                pieces.insert(on, bicycle);
            }
        }
        Elsewhere {
            drawing,
            layers: HashMap::new(),
            near,
            pieces,
        }
    }

    /// The bodies of those who move, for the shaders, in such a room.
    pub fn solids_receded(&self, eye: Eye) -> HashMap<ObjectId, Solid> {
        let mut solids = self.solids();
        for (id, solid) in &mut solids {
            let near = self.near_now(*id).unwrap_or_default();
            solid.bend(|p| eye.sees(p, near));
        }
        solids
    }

    /// Where something is that was pointed at from another side, on the side it's played on.
    pub fn there(&self, id: Option<ObjectId>, view: View, eye: Option<Eye>, at: Pt) -> Pt {
        let own = self.view();
        let mut at = at;
        if let Some(eye) = eye.and_then(|eye| eye.recedes(view)) {
            // As near as it is from there, or as the first player.
            let who = self.figures[0].as_ref().map(|f| f.seen_as);
            let id = id.or(who);
            let near = id.and_then(|id| self.near_now(id)).unwrap_or_default();
            let spot = id.and_then(|id| self.one_moved(id));
            let spot = spot.map(|o| o.shape.bounds().center());
            let spot = spot.or_else(|| Some(own.see(self.spot_of(0)?).0));
            let near = self.seen_at(view, spot.unwrap_or_default(), near).1;
            at = eye.unsees(at, near);
        }
        if own == view {
            return at;
        }
        let model = id.and_then(|id| self.one_moved(id));
        let spot = model.and_then(|o| Some(o.shape.model()?.at()));
        let spot = spot.or_else(|| self.spot_of(0)).unwrap_or_default();
        // As near as it is on the side it's played on, if that can be told from there, or else
        // as near as it is from there.
        let near = |t: f64| own.see(view.unsee(at, t)).1;
        let by = near(1.0) - near(0.0);
        let t = if by.abs() > 1e-3 {
            (own.see(spot).1 - near(0.0)) / by
        } else {
            view.see(spot).1
        };
        own.see(view.unsee(at, t)).0
    }

    /// How near someone is, on the side it's played on: as what they're on.
    pub(super) fn near_of(&self, figure: &Figure) -> f64 {
        if self.is_plan {
            return 0.0;
        }
        let on = figure.on().and_then(|id| self.before.get(id));
        let on = on.and_then(|o| o.shape.model()).map(|m| m.stands()[2]);
        on.unwrap_or_else(|| self.depth(figure))
    }

    /// As it's [posed](Self::posed), but looked at from another side. `flat` is the drawing
    /// before it was played, for what's flat on the wall.
    /// `was` is how it was seen from there last: how things look that only went elsewhere isn't
    /// worked out again.
    pub fn seen_from(
        &self,
        view: View,
        flat: &Drawing,
        eye: Option<Eye>,
        was: &Elsewhere,
    ) -> Elsewhere {
        let own = self.view();
        let mut drawing = self.moved();
        self.hang_paintings(&mut drawing);
        let stunts = self.figures.iter().flatten();
        let stunts: Vec<_> = stunts.filter_map(|f| self.stunt(f)).collect();
        let held: Vec<_> = self.held().collect();
        drawing.repose(|o| {
            let found = stunts.iter().find(|(id, _)| *id == o.id);
            let stunt = found.map(|(_, stunt)| stunt.shape(&o.shape));
            let emptied = || self.emptied.contains(&o.id).then(|| o.shape.emptied())?;
            let fan = || self.fans.iter().find(|f| f.id == o.id)?.seen(&o.shape);
            let shape = stunt.or_else(emptied).or_else(fan);
            let ridden = self.bicycle(o.id);
            let ridden = ridden.and_then(|b| b.seen(shape.as_ref().unwrap_or(&o.shape)));
            let shape = ridden.or(shape);
            let rolled = self.rolled(o.id, shape.as_ref().unwrap_or(&o.shape));
            let shape = rolled.or(shape);
            // What's in someone's hands is as near as they are.
            let near = held
                .iter()
                .find(|(id, _)| *id == o.id)
                .map(|(_, near)| *near);
            let shape = match (shape, near) {
                (shape, None) => shape?,
                (shape, Some(near)) => {
                    let shape = shape.unwrap_or_else(|| o.shape.clone());
                    let model = shape.model()?.clone();
                    Shape::Model(model.brought(own, near))
                }
            };
            Some((shape, o.traits, o.paint.clone()))
        });
        let doors: Vec<_> = self.doors_from(&drawing, view);
        let balloons: Vec<_> = self.balloons_from(&drawing, view);
        let animals = self.animals.iter().filter_map(|a| {
            let o = drawing.get(a.id)?;
            Some((a.id, self.animal_from(a, &o.shape, view)?))
        });
        let people = self.figures.iter().flatten();
        let people = people.filter_map(|f| Some((f.seen_as, self.figure_from(f, view)?)));
        let mut moving: HashMap<_, _> = animals.collect();
        moving.extend(people);

        drawing.aim(view);
        for figure in self.figures.iter().flatten().filter(|f| f.id.is_none()) {
            drawing.add_guest(
                figure.seen_as,
                figure.style,
                Shape::Figure { lines: Vec::new() },
            );
        }
        drawing.repose(|o| {
            let replaced = doors.iter().chain(&balloons).find(|(id, _)| *id == o.id);
            if let Some((_, shape)) = replaced {
                return Some((shape.clone(), o.traits, None));
            }
            if let Some(now) = moving.get(&o.id) {
                let lines = now.lines.clone();
                return Some((Shape::Figure { lines }, o.traits, None));
            }
            if o.shape.model().is_some() {
                return None;
            }
            // From another side than the front it was only looked at.
            let was = flat.get(o.id).filter(|_| !own.is_drawn_on());
            let shape = was.map_or(&o.shape, |o| &o.shape);
            let seen = shape.on_wall(view);
            if seen.is_none() && was.is_none() {
                return None;
            }
            Some((
                seen.unwrap_or_else(|| shape.clone()),
                o.traits,
                was.and_then(|o| o.paint.clone()),
            ))
        });
        let near = |o: &Object| {
            let moving = moving.get(&o.id).map(|m| m.near);
            let was = || self.before.get(o.id)?.shape.model();
            let model = || Some(o.shape.model().or_else(was)?.clone().aimed(view).nearness());
            moving.or_else(model)
        };
        drawing.sort_by_near(near);
        let lined = drawing.objects().iter();
        let lined = lined.filter(|o| o.shape.model().is_none());
        let near = lined.filter_map(|o| Some((o.id, near(o)?))).collect();
        for figure in self.figures.iter().flatten() {
            let id = figure.seen_as;
            match (figure.on(), moving.get(&id)) {
                (Some(on), Some(now)) if now.is_behind => drawing.put_after(on, id),
                (Some(on), _) => drawing.put_after(id, on),
                _ => {}
            }
        }
        drawing.replace_each(|o| seen_as(o, eye, was));
        let layers = moving.into_iter().map(|(id, now)| (id, now.layers));
        let mut layers: HashMap<_, _> = layers.collect();
        if let Some(eye) = eye.and_then(|eye| eye.recedes(view)) {
            // What's only lines gets smaller as a whole.
            let near: &HashMap<ObjectId, f64> = &near;
            drawing.repose(|o| {
                if o.shape.model().is_some() {
                    return None;
                }
                let near = *near.get(&o.id)?;
                let to = |p| eye.sees(p, near);
                Some((o.shape.map(to), o.traits, o.painted(to)))
            });
            for (id, layers) in &mut layers {
                let near = near.get(id).copied().unwrap_or_default();
                let k = eye.shrinks(near);
                for layer in layers {
                    let pieces = layer.pieces.iter_mut().flatten();
                    pieces.for_each(|p| *p = eye.sees(*p, near));
                    layer.near *= k;
                    layer.deep *= k;
                }
            }
        }
        let mut pieces = HashMap::new();
        for (who, on) in self.riders() {
            let at = |id| drawing.objects().iter().position(|o| o.id == id);
            let is_before = at(who) > at(on);
            let astride = layers.get(&who).and_then(|l| Astride::of(l));
            let Some(astride) = astride.filter(|_| is_before) else {
                continue;
            };
            let mut bicycle = drawing.get(on).map_or_else(Vec::new, |o| o.shape.pieces());
            drawing.repose(|o| {
                let lines = (o.id == who).then(|| o.shape.lines())?;
                let lines = astride.shown(&lines, &bicycle);
                Some((Shape::Figure { lines }, o.traits, o.paint.clone()))
            });
            bicycle.extend(astride.far);
            pieces.extend([(who, astride.near), (on, bicycle)]);
        }
        Elsewhere {
            drawing,
            layers,
            near,
            pieces,
        }
    }

    /// What people have in their hands, and what animals are up on, with how near that is.
    fn held(&self) -> impl Iterator<Item = (ObjectId, f64)> {
        let figures = self.figures.iter().flatten();
        figures.filter_map(|f| {
            let body = f.carries?.body();
            let mover = self.movers.iter().find(|m| m.body == body)?;
            Some((mover.id, self.near_of(f)))
        })
    }

    /// Where a place in the drawing it's played on, so near, is seen from there.
    pub(super) fn seen_at(&self, view: View, p: Pt, near: f64) -> (Pt, f64) {
        view.see(self.view().unsee(p, near))
    }

    fn doors_from(&self, drawing: &Drawing, view: View) -> Vec<(ObjectId, Shape)> {
        let doors = self.doors.iter().filter_map(|door| {
            let o = drawing.get(door.id)?;
            let near = o.shape.model().map_or(0.0, |m| m.stands()[2]);
            let see = |p, by| self.seen_at(view, p, near + by).0;
            let shape = deeds::opened_from(o, crate::body::eased(door.open), see)?;
            Some((door.id, shape))
        });
        doors.collect()
    }

    /// Balloons are round from everywhere, and what's left of one flies apart.
    fn balloons_from(&self, drawing: &Drawing, view: View) -> Vec<(ObjectId, Shape)> {
        let away = self.balloons.iter().filter(|b| self.is_away(b.id));
        let balloons = away.filter_map(|b| {
            let o = drawing.get(b.id)?;
            let near = o.shape.model().map_or(0.0, |m| m.stands()[2]);
            let holder = self.held().find(|(id, _)| *id == b.id);
            let near = holder.map_or(near, |(_, near)| near);
            let shape = self.balloon(o)?;
            let from = shape.bounds().center();
            let to = self.seen_at(view, from, near).0;
            let mut lines = shape.lines();
            for p in lines.iter_mut().flatten() {
                *p = to + (*p - from);
            }
            Some((b.id, Shape::Figure { lines }))
        });
        balloons.collect()
    }

    fn animal_from(&self, animal: &Animal, shape: &Shape, view: View) -> Option<Moving> {
        let model = shape.model()?;
        let (now, about) = animal.stance(shape)?;
        let kind = model.kind();
        let own = self.view().round();
        let sight = |way: f64| Sight::of(view, way + own - view.round());
        let seen = beast::seen_from(kind, &now, sight)?;
        let on = self.perch(animal);
        let near = on.and_then(|o| o.shape.model()).unwrap_or(model).stands()[2];
        let (at, near) = self.seen_at(view, about.at, near);
        let (middle, scale) = (beast::middle(kind)?, sight(0.0).scale());
        let place = |p: &Pt| at + pt((p.x - middle) * about.wide, -p.y * about.high) * scale;
        let deep = model.size()[1] / 2.0;
        let layers = seen.parts.iter().map(|part| Layer {
            pieces: placed(&part.pieces, place),
            near: near + part.near * about.high * scale,
            deep,
            skin: Vec::new(),
        });
        Some(Moving {
            layers: layers.collect(),
            lines: lines(&seen.lines, place),
            near,
            is_behind: false,
        })
    }

    fn figure_from(&self, figure: &Figure, view: View) -> Option<Moving> {
        let round = self.view().round() - view.round();
        // From above the way they look is known, and else how far they're turned.
        let way = figure.above.as_ref().map(|above| above.way - 90.0);
        let sight = |turn: f64| Sight::of(view, way.unwrap_or(turn) + round);
        let looks = std::cell::Cell::new(1.0);
        let still = figure.looks.seen_from(|turn| {
            let sight = sight(turn);
            looks.set(sight.turn().to_radians().cos());
            sight
        });
        let foot = if figure.above.is_some() {
            walker::MIDDLE
        } else {
            Pt::default()
        };
        let foot = self.placed(figure)?(foot);
        let (at, near) = self.seen_at(view, foot, self.near_of(figure) + self.swung(figure)[1]);
        let k = figure.height() * 1000.0 * Sight::of(view, 0.0).scale();
        let place = |p: &Pt| at + pt(p.x, -p.y) * k;
        let mut now = Moving {
            lines: still.lines,
            layers: still.layers,
            near,
            is_behind: looks.get() < -LOOKS_AWAY,
        };
        if let Some(lines) = Self::bursting(figure, &now.lines, false) {
            let pieces = if figure.leaving.is_none() {
                let pieces: Vec<_> = now.layers.iter().flat_map(|l| l.pieces.clone()).collect();
                walker::swollen(&pieces, figure.air, figure.here, false)
            } else {
                Vec::new()
            };
            now.layers = vec![Layer {
                pieces,
                near: 0.0,
                deep: 0.25,
                skin: Vec::new(),
            }];
            now.lines = lines;
        } else if let Some(window) = self.window(figure) {
            // In a car: only what's seen in its windows, and nothing from above.
            now.lines = if view.is_level() {
                walker::above(now.lines, window)
            } else {
                Vec::new()
            };
            now.layers.clear();
        }
        now.lines = lines(&now.lines, place);
        for layer in &mut now.layers {
            *layer = layer.placed(|p| place(&p), k);
            layer.nearer(near);
        }
        Some(now)
    }
}

/// An object as `eye` sees it. How a thing looks that only went elsewhere since it `was` seen
/// last isn't worked out again.
fn seen_as(o: &Arc<Object>, eye: Option<Eye>, was: &Elsewhere) -> Option<Arc<Object>> {
    let new = looked_at(o, eye);
    let now = new.as_ref().unwrap_or(o);
    let known = || {
        let before = was.drawing.get(o.id)?.shape.model()?;
        let model = now.shape.model()?.clone().looks_as(before);
        let mut new = Object::clone(now);
        new.shape = Shape::Model(model);
        Some(Arc::new(new))
    };
    known().or(new)
}

fn lines(all: &[Vec<Pt>], place: impl Fn(&Pt) -> Pt) -> Vec<Vec<Pt>> {
    all.iter().map(|l| l.iter().map(&place).collect()).collect()
}

/// Pieces without hollows where they are in the drawing: they go round the other way there.
fn placed(pieces: &[Vec<Pt>], place: impl Fn(&Pt) -> Pt) -> Vec<Vec<Pt>> {
    let placed = pieces
        .iter()
        .map(|p| hull(&p.iter().map(&place).collect::<Vec<_>>()));
    placed.filter(|p| p.len() > 2).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{STYLE, scene};
    use super::*;
    use crate::catalog::THINGS;

    const NOBODY: [Controls; PLAYERS] = [Controls {
        across: 0.0,
        along: 0.0,
        run: false,
        jump: false,
        crouch: false,
        act: false,
    }; PLAYERS];

    fn from(play: &Play, view: View) -> Elsewhere {
        play.seen_from(view, &play.before, None, &Elsewhere::default())
    }

    fn bounds(there: &Elsewhere, id: ObjectId) -> Bounds {
        there.drawing.get(id).unwrap().shape.bounds()
    }

    #[test]
    fn everyone_stands_in_the_same_place_from_every_side() {
        let things = [("person", 0.0), ("cat", 1500.0), ("child", 3000.0)];
        let (mut play, ids) = scene(&things, None);
        let walks = Controls {
            across: 1.0,
            ..NOBODY[0]
        };
        for (i, controls) in [NOBODY[0], walks].into_iter().enumerate() {
            for _ in 0..40 {
                play.advance(0.02, [controls, NOBODY[1]], &Forces::default());
            }
            let [x, y, _] = play.spot_of(0).unwrap();
            for view in View::ALL {
                let there = from(&play, view);
                assert_eq!(there.drawing.view(), view);
                for id in &ids {
                    let is = bounds(&there, *id);
                    assert!(is.width() > 10.0 && is.height() > 10.0, "{view:?} {is:?}");
                    assert!(!there.pieces(*id).unwrap().is_empty());
                }
                let is = bounds(&there, ids[0]);
                let middle = view.see([x, y, 0.0]).0;
                if view.is_level() {
                    assert!(is.max.y.abs() < 40.0, "{i} {view:?} {is:?}");
                    assert!((1500.0..2300.0).contains(&is.height()), "{view:?} {is:?}");
                }
                assert!((is.center().x - middle.x).abs() < 450.0, "{view:?} {is:?}");
            }
        }
    }

    #[test]
    fn who_sits_is_behind_the_back_of_their_chair_from_behind() {
        let (mut play, ids) = scene(&[("sitter", 0.0), ("ball", 2000.0)], None);
        for _ in 0..40 {
            play.advance(0.05, NOBODY, &Forces::default());
        }
        for view in View::ALL {
            let there = from(&play, view);
            assert!(bounds(&there, ids[0]).height() > 100.0, "{view:?}");
        }
    }

    #[test]
    fn who_plays_from_above_stands_upright_from_the_front() {
        let person = THINGS.iter().find(|t| t.words.contains(&"person")).unwrap();
        let mut d = Drawing::default();
        let (shape, traits) = person.placed(Pt::default(), None).remove(0);
        let id = d.add_with(STYLE, shape, traits);
        d.aim(View::Above);
        let mut play = Play::new(&d, true, Some(id));
        for _ in 0..40 {
            play.advance(0.02, NOBODY, &Forces::default());
        }
        let is = bounds(&from(&play, View::Front), id);
        assert!(is.max.y.abs() < 40.0, "{is:?}");
        assert!((1500.0..2300.0).contains(&is.height()), "{is:?}");
    }

    #[test]
    fn what_opens_or_flies_is_seen_from_every_side() {
        let (mut play, ids) = scene(&[("door", 0.0), ("fan", 3000.0)], None);
        play.grab(ids[0], Pt::default());
        play.drop_it();
        for _ in 0..40 {
            play.advance(0.05, NOBODY, &Forces::default());
        }
        let wide = |view| bounds(&from(&play, view), ids[0]).width();
        // Seen along the wall, the leaf comes out of it.
        let closed = play.before.get(ids[0]).unwrap().shape.bounds().width();
        assert!(wide(View::Left) > 0.5 * closed);
        assert!((wide(View::Front) - wide(View::Back)).abs() < 5.0);
    }

    #[test]
    fn looking_seen_from_changes_nothing_and_points_where_it_points() {
        let (play, ids) = scene(&[("ball", 500.0), ("person", 2000.0)], None);
        let was = play.posed();
        for view in View::ALL {
            let there = from(&play, view);
            let at = bounds(&there, ids[0]).center();
            let own = play.there(Some(ids[0]), view, None, at);
            let ball = was.get(ids[0]).unwrap().shape.bounds();
            assert!(
                own.dist(ball.center()) < 1.0 || view == View::Above,
                "{view:?} {own:?}"
            );
        }
        assert_eq!(play.posed(), was);
    }

    #[test]
    fn in_a_receding_room_people_get_smaller_as_things_do() {
        let (play, ids) = scene(&[("chair", 0.0), ("person", 2000.0)], None);
        let was = play.posed();
        let eye = Eye::receding(1000.0, crate::eye::Held::default(), 3000.0);
        let there = play.receded(eye, &Elsewhere::default());
        // Of what's drawn: a thing is as large as it is from anywhere.
        let drawn = |d: &Drawing, id| {
            let lines = d.get(id).unwrap().shape.lines();
            Bounds::around(lines.into_iter().flatten()).unwrap()
        };
        let part = |id| drawn(&there.drawing, id).height() / drawn(&was, id).height();
        for id in &ids {
            assert!((0.5..0.98).contains(&part(*id)), "{}", part(*id));
            // A place on it is found again on the side it's played on.
            let at = drawn(&there.drawing, *id).center();
            let own = play.there(Some(*id), play.view(), Some(eye), at);
            let was = drawn(&was, *id);
            assert!(own.dist(was.center()) < 60.0, "{own:?} {was:?}");
        }
        assert!((part(ids[0]) - part(ids[1])).abs() < 0.1);
        // Whoever moves has a body there, as large as they're seen.
        let solids = play.solids_receded(eye);
        let low = solids[&ids[1]].corners.iter().map(|c| c.at[1]);
        let low = f64::from(low.fold(f32::MIN, f32::max));
        assert!((low - drawn(&there.drawing, ids[1]).max.y).abs() < 30.0);
    }
}
