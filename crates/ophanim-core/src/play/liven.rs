//! One person or animal does something once, without Play: what they do there by themselves.

use super::*;
use crate::eye::Depth;
use crate::front;
use crate::mesh::View;
use crate::outline::uncovered;
use crate::solid::Solid;

/// How long who sits has their phone, or nods off, seconds.
const PASTIME: f64 = 7.0;
/// How long an animal wags its tail and how long it sits, seconds.
const WAGS: f64 = 2.6;
const SITS: f64 = 4.0;
/// How long before the end it gets up again, and is as it was, seconds.
const GETS_UP: f64 = 1.2;
/// How nearly along the wall someone must look who isn't drawn only from there, as a cosine.
const ALONG: f64 = 0.9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    Yawns,
    Waves,
    /// Has their phone, or nods off.
    Sits {
        naps: bool,
    },
    Wags,
    SitsDown,
    Hops,
}

impl Does {
    /// What someone may do; nothing for what doesn't live.
    fn of(o: &Object) -> &'static [Self] {
        if !matches!(o.shape.view(), None | Some(View::Front)) {
            return &[];
        }
        if o.shape.yawning(0.0).is_some() {
            return &[Self::Yawns, Self::Waves];
        }
        let is_askew = |m: &Model| m.tilt() != 0.0 || m.yaw().to_radians().cos().abs() < ALONG;
        if o.shape.turn() != 0.0 || o.shape.model().is_some_and(is_askew) {
            return &[];
        }
        if bystanders::is_child(o) {
            &[Self::Waves]
        } else if o.shape.emptied().is_some() {
            &[Self::Sits { naps: false }, Self::Sits { naps: true }]
        } else if o.traits.role.is_some_and(|r| r.what == Use::Stroke) {
            &[Self::Wags, Self::SitsDown, Self::Hops]
        } else {
            &[]
        }
    }

    /// Seconds.
    fn lasts(self) -> f64 {
        match self {
            Self::Yawns => front::YAWN,
            Self::Waves => front::WAVE,
            Self::Sits { .. } => PASTIME,
            Self::Wags => WAGS,
            Self::SitsDown => SITS,
            Self::Hops => animals::GLAD,
        }
    }
}

/// Someone who's doing something.
#[derive(Debug)]
pub struct Liven {
    was: Object,
    /// Whose eye they're seen from, in perspective.
    eye: Option<Eye>,
    does: Does,
    since: f64,
    /// Whether they're about to be as they were.
    ends: bool,
    /// For what isn't only drawn another way: them alone, standing on the floor, and how far
    /// down they were moved for it.
    alone: Option<(Play, f64)>,
}

impl Liven {
    /// Whether it's someone, or an animal, who can, as they're seen from this side. Who's flat
    /// on the wall is only moved where they're drawn.
    pub fn can(o: &Object, side: View) -> bool {
        (o.shape.model().is_some() || side.is_drawn_on()) && !Does::of(o).is_empty()
    }

    /// Has them do one of the things they may, by any number.
    pub fn new(o: &Object, any: u64) -> Option<Self> {
        let may = Does::of(o);
        let which = (hash(any) * may.len() as f64) as usize;
        Self::doing(o, *may.get(which)?)
    }

    fn doing(o: &Object, does: Does) -> Option<Self> {
        let mut now = Self {
            was: o.clone(),
            eye: None,
            does,
            since: 0.0,
            ends: false,
            alone: None,
        };
        if o.shape.yawning(0.0).is_none() {
            let down = -o.shape.bounds().max.y;
            let to = |p: Pt| p + pt(0.0, down);
            let traits = Traits {
                locked: false,
                motion: Motion::Fixed,
                ..o.traits.map(to)
            };
            let mut drawing = Drawing::default();
            drawing.add_with(o.style, o.shape.map(to), traits);
            let mut play = Play::new(&drawing, false, None);
            play.begin(does)?;
            now.alone = Some((play, down));
        }
        Some(now)
    }

    pub fn id(&self) -> ObjectId {
        self.was.id
    }

    /// Whether they're still where they were when it began, and looked at from the same side.
    pub fn is_of(&self, o: &Object) -> bool {
        self.was.id == o.id && self.was.shape == o.shape && self.was.shape.view() == o.shape.view()
    }

    /// Has them seen from there.
    pub fn look_from(&mut self, eye: Option<Eye>) {
        self.eye = eye;
    }

    /// Where a point of them is seen that's `down` from where they are: they're flat, so all
    /// of them is as much smaller as they're farther away.
    fn seen(&self, down: f64) -> impl Fn(Pt) -> Pt + use<> {
        let near = Depth::near_of(&self.was, View::Front);
        let eye = self.eye;
        move |p| {
            let p = p - pt(0.0, down);
            eye.map_or(p, |eye| eye.at + (p - eye.at) * eye.shrinks(near))
        }
    }

    pub fn is_over(&self) -> bool {
        self.since >= self.does.lasts()
    }

    /// Lets `seconds` pass.
    pub fn advance(&mut self, seconds: f64) {
        self.since += seconds;
        let ends = self.since > self.does.lasts() - GETS_UP;
        if let Some((play, _)) = &mut self.alone {
            if ends && !self.ends {
                play.finish();
            }
            play.advance(seconds, [Controls::default(); PLAYERS], &Forces::default());
        }
        self.ends = ends;
    }

    /// Them as they are now; `None` once it's over.
    pub fn shape(&self) -> Option<Shape> {
        if self.is_over() {
            return None;
        }
        let mut lines = Vec::new();
        let down = match &self.alone {
            Some((play, down)) => {
                let mut nearer = Vec::new();
                // Who sits is apart from their chair then, and hides some of it.
                for o in play.posed().objects().iter().rev() {
                    let by: Vec<_> = nearer.iter().collect();
                    lines.extend(uncovered(&o.shape.lines(), &by));
                    nearer.extend(play.pieces(o.id).unwrap_or_else(|| o.shape.pieces()));
                }
                *down
            }
            None => {
                let shape = &self.was.shape;
                let now = match self.does {
                    Does::Yawns => shape.yawning(self.since),
                    _ => shape.waving(self.since),
                };
                lines = now?.lines();
                0.0
            }
        };
        let to = self.seen(down);
        lines.iter_mut().flatten().for_each(|p| *p = to(*p));
        Some(Shape::Figure { lines })
    }

    /// What they hide now, in pieces without hollows; `None` if it's what they usually do.
    pub fn pieces(&self) -> Option<Vec<Vec<Pt>>> {
        let (play, down) = self.alone.as_ref()?;
        let posed = play.posed();
        let all = posed.objects().iter();
        let all = all.flat_map(|o| play.pieces(o.id).unwrap_or_else(|| o.shape.pieces()));
        let mut all: Vec<_> = all.collect();
        let to = self.seen(*down);
        all.iter_mut().flatten().for_each(|p| *p = to(*p));
        Some(all)
    }

    /// Their body, and what they sit on, to be lit; `None` for who is only drawn another way.
    pub fn solid(&self) -> Option<Solid> {
        let (play, down) = self.alone.as_ref()?;
        let mut bodies = play.solids();
        let mut whole = Solid::default();
        for o in play.posed().objects() {
            let own = |model: &Model| Solid::of(model).placed(model);
            let body = bodies.remove(&o.id).or_else(|| o.shape.model().map(own));
            whole.join(body.or_else(|| crate::solid::of_symbol(&o.shape))?);
        }
        whole.bend(self.seen(*down));
        whole.lines = self.shape()?.lines();
        Some(whole)
    }
}

impl Play {
    /// Has the only one there begin with that; `None` if there's nobody who can.
    fn begin(&mut self, does: Does) -> Option<()> {
        if let Some(animal) = self.animals.first_mut() {
            animal.begin(does == Does::SitsDown, does == Does::Hops);
            return Some(());
        }
        let figure = self.figures.iter_mut().skip(PLAYERS).flatten().next()?;
        if let Does::Sits { naps } = does {
            figure.looks.stop_waving();
            figure.looks.begin_pastime(naps);
        } else {
            figure.looks.wave();
        }
        Some(())
    }

    /// Has them be as they were, in the time it takes.
    fn finish(&mut self) {
        for animal in &mut self.animals {
            animal.finish();
        }
        for figure in self.figures.iter_mut().flatten() {
            figure.looks.end_pastime(GETS_UP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    fn one(word: &str) -> Object {
        let (play, ids) = scene(&[(word, 300.0)], None);
        play.before.get(ids[0]).unwrap().clone()
    }

    #[test]
    fn everyone_who_lives_does_something_and_is_as_before() {
        for word in ["person", "child", "sitting", "cat", "dog"] {
            let o = one(word);
            assert!(!Does::of(&o).is_empty(), "{word}");
            // In the air too.
            let up = Object {
                shape: o.shape.map(|p| p - pt(0.0, 700.0)),
                traits: o.traits.map(|p| p - pt(0.0, 700.0)),
                ..o.clone()
            };
            for o in [o, up] {
                for does in Does::of(&o) {
                    let mut now = Liven::doing(&o, *does).unwrap();
                    let was = o.shape.bounds();
                    let mut seen: Vec<Shape> = Vec::new();
                    while !now.is_over() {
                        let shape = now.shape().unwrap();
                        let b = shape.bounds();
                        let off = (b.max.y - was.max.y).abs();
                        assert!(off < 300.0, "{word} {does:?} {off}");
                        let off = (b.center().x - was.center().x).abs();
                        assert!(off < 300.0, "{word} {does:?} {off}");
                        seen.push(shape);
                        now.advance(1.0 / 30.0);
                    }
                    assert!(now.shape().is_none());
                    assert!(seen.windows(2).any(|w| w[0] != w[1]), "{word} {does:?}");
                    let first = seen.first().unwrap().bounds();
                    let last = seen.last().unwrap().bounds();
                    let off = first.min.dist(last.min).max(first.max.dist(last.max));
                    assert!(off < 60.0, "{word} {does:?}: {off} at the end");
                }
            }
        }
    }

    #[test]
    fn who_is_flat_moves_where_they_are_drawn() {
        let b = Symbol::Person.standing_at(500.0);
        let shape = Shape::Symbol {
            symbol: Symbol::Person,
            a: b.min,
            b: b.max,
            turn: 0.0,
            mirrored: false,
        };
        let mut drawing = Drawing::default();
        let id = drawing.add(one("cat").style, shape);
        let o = drawing.get(id).unwrap().clone();
        assert!(Liven::can(&o, View::Front));
        assert!(!Liven::can(&o, View::Isometric) && !Liven::can(&o, View::Back));
        // On the wall, behind the front of the room.
        let eye = Some(Eye::receding(2500.0, Default::default(), 3000.0));
        let seen = crate::eye::Eyed::default().see(&drawing, eye);
        let mut now = Liven::new(&o, 1).unwrap();
        now.look_from(eye);
        let (now, seen) = (
            now.shape().unwrap().bounds(),
            seen.objects()[0].shape.bounds(),
        );
        assert!(seen.height() < b.height() * 0.8);
        assert!(
            (now.height() - seen.height()).abs() < 40.0,
            "{now:?} {seen:?}"
        );
        assert!((now.max.y - seen.max.y).abs() < 1.0);
    }

    #[test]
    fn they_are_seen_in_perspective_and_have_a_body() {
        for word in ["person", "sitting", "cat"] {
            let (play, ids) = scene(&[(word, 900.0)], None);
            // Up on something, far behind the front of the room.
            let mut was = Object::clone(&play.before.objects()[0]);
            let model = was.shape.model().unwrap().clone();
            was.shape = Shape::Model(model.put_from_wall(500.0)).map(|p| p - pt(0.0, 700.0));
            let was = Arc::new(was);
            assert_eq!(was.id, ids[0]);
            let eye = Eye::receding(2500.0, Default::default(), 3000.0);
            for eye in [None, Some(eye)] {
                let seen = looked_at(&was, eye).unwrap_or_else(|| Arc::clone(&was));
                let mut now = Liven::new(&was, 1).unwrap();
                now.look_from(eye);
                // Its bounds would be those without perspective.
                let around =
                    |shape: &Shape| Bounds::around(shape.lines().into_iter().flatten()).unwrap();
                let (now_at, at) = (around(&now.shape().unwrap()), around(&seen.shape));
                let high = |b: Bounds| b.height() / around(&was.shape).height();
                assert_eq!(high(at) < 0.8, eye.is_some(), "{word}");
                let off = now_at.min.dist(at.min).max(now_at.max.dist(at.max));
                // Who sits holds their feet a little otherwise.
                assert!(off < 110.0, "{word} {off} {now_at:?} {at:?}");
                assert_eq!(now.solid().is_some(), word != "person");
                assert!(now.solid().is_none_or(|s| !s.corners.is_empty()));
            }
        }
    }

    #[test]
    fn things_and_who_is_seen_from_above_do_nothing() {
        for word in ["chair", "ball", "tree", "box"] {
            assert!(!Liven::can(&one(word), View::Front), "{word}");
        }
        let mut cat = one("cat");
        let model = Model::new(Kind::Cat, View::Above, Pt::default(), 0);
        cat.shape = Shape::Model(model);
        assert!(!Liven::can(&cat, View::Front));
    }

    #[test]
    fn who_stands_is_as_drawn_when_a_gesture_begins_and_ends() {
        // Every build, looking either way and turned.
        for i in 0..24 {
            let model = Model::new(Kind::Person, View::Front, pt(300.0, 0.0), i);
            let mut model = model.spun(f64::from(i as u32 % 4) * 40.0);
            if i % 2 == 1 {
                model = model.flipped(false, Pt::default());
            }
            let was = Shape::Model(model);
            for now in [
                was.yawning(0.0),
                was.yawning(crate::front::YAWN - 1e-6),
                was.waving(0.0),
                was.waving(crate::front::WAVE - 1e-6),
            ] {
                let (now, was) = (now.unwrap().lines(), was.lines());
                for p in now.iter().flatten() {
                    let sides = was.iter().flat_map(|line| line.windows(2));
                    let far = sides.map(|s| crate::geom::segment_distance(*p, s[0], s[1]));
                    let far = far.fold(f64::MAX, f64::min);
                    assert!(far < 0.1, "{i}: {far} mm");
                }
            }
            // And they do move.
            assert!(was.waving(1.0).unwrap().lines() != was.lines());
        }
    }
}
