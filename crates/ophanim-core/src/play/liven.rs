//! One person or animal does something once, without Play: what they do there by themselves.

use super::*;
use crate::front;
use crate::mesh::View;
use crate::outline::uncovered;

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
    does: Does,
    since: f64,
    /// Whether they're about to be as they were.
    ends: bool,
    /// For what isn't only drawn another way: them alone, standing on the floor, and how far
    /// down they were moved for it.
    alone: Option<(Play, f64)>,
}

impl Liven {
    /// Whether it's someone, or an animal, who can.
    pub fn can(o: &Object) -> bool {
        !Does::of(o).is_empty()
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

    /// Whether they're still where they were when it began.
    pub fn is_of(&self, o: &Object) -> bool {
        self.was.id == o.id && self.was.shape == o.shape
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
        match (&self.alone, self.does) {
            (Some((play, down)), _) => {
                let mut lines = Vec::new();
                let mut nearer = Vec::new();
                // Who sits is apart from their chair then, and hides some of it.
                for o in play.posed().objects().iter().rev() {
                    let by: Vec<_> = nearer.iter().collect();
                    lines.extend(uncovered(&o.shape.lines(), &by));
                    nearer.extend(play.pieces(o.id).unwrap_or_else(|| o.shape.pieces()));
                }
                raise(&mut lines, *down);
                Some(Shape::Figure { lines })
            }
            (None, Does::Yawns) => self.was.shape.yawning(self.since),
            (None, _) => self.was.shape.waving(self.since),
        }
    }

    /// What they hide now, in pieces without hollows; `None` if it's what they usually do.
    pub fn pieces(&self) -> Option<Vec<Vec<Pt>>> {
        let (play, down) = self.alone.as_ref()?;
        let posed = play.posed();
        let all = posed.objects().iter();
        let all = all.flat_map(|o| play.pieces(o.id).unwrap_or_else(|| o.shape.pieces()));
        let mut all: Vec<_> = all.collect();
        raise(&mut all, *down);
        Some(all)
    }
}

/// Back up from the floor.
fn raise(lines: &mut [Vec<Pt>], by: f64) {
    for p in lines.iter_mut().flatten() {
        p.y -= by;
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
    fn things_and_who_is_seen_from_above_do_nothing() {
        for word in ["chair", "ball", "tree", "box"] {
            assert!(!Liven::can(&one(word)), "{word}");
        }
        let mut cat = one("cat");
        let model = Model::new(Kind::Cat, View::Above, Pt::default(), 0);
        cat.shape = Shape::Model(model);
        assert!(!Liven::can(&cat));
    }
}
