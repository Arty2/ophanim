//! What's drawn in the air comes down when Play starts: furniture, plants, cars and whoever
//! sits or stands, onto what's under them or the floor. Stopping puts it all back.

use super::*;

/// What's this near to what it stands on isn't in the air, millimetres.
const RESTS: f64 = 25.0;
/// The part of something's width that must be over what holds it, from its middle.
const OVER: f64 = 0.6;

/// Whether it's something that stands: not a picture, a line, or what flies or floats.
fn stands(o: &Object) -> bool {
    if o.traits.locked || o.traits.motion != Motion::Fixed {
        return false;
    }
    match o.shape.model() {
        Some(model) => {
            let kind = model.kind();
            let is_free = matches!(
                kind,
                Kind::Ball | Kind::Balloon | Kind::Rocket | Kind::Form | Kind::Text
            );
            !is_free
        }
        None => o.shape.person().is_some(),
    }
}

fn is_seat(o: &Object) -> bool {
    let what = o.traits.role.map(|r| r.what);
    matches!(what, Some(Use::Sit | Use::Perch | Use::SitFront | Use::Lie))
}

fn is_sitting(o: &Object) -> bool {
    let symbol = o.shape.person().map(|(symbol, _)| symbol);
    symbol == Some(Symbol::Sitting) || o.shape.model().is_some_and(|m| m.kind() == Kind::Sitting)
}

/// How high what's in `line` is within `from`–`to` across, millimetres down the drawing:
/// its highest there at or below `under`.
fn top_within(line: &[Pt], from: f64, to: f64, under: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    let mut take = |y: f64| {
        if y >= under {
            best = Some(best.map_or(y, |b| b.min(y)));
        }
    };
    for w in line.windows(2) {
        let (mut a, mut b) = (w[0], w[1]);
        if a.x > b.x {
            std::mem::swap(&mut a, &mut b);
        }
        let (left, right) = (a.x.max(from), b.x.min(to));
        if left > right {
            continue;
        }
        for x in [left, right] {
            let part = if b.x > a.x {
                (x - a.x) / (b.x - a.x)
            } else {
                0.0
            };
            take(a.y + (b.y - a.y) * part);
        }
    }
    best
}

/// How far down something with these bounds goes, millimetres, onto what of `under` is
/// there, or else the floor.
fn fall(bounds: Bounds, under: &[&Object]) -> f64 {
    let middle = bounds.center().x;
    let half = bounds.width() * OVER / 2.0;
    let (from, to) = (middle - half, middle + half);
    let lowest = bounds.max.y - RESTS;
    let support = under.iter().filter_map(|o| {
        let shape = &o.shape;
        match shape {
            Shape::Model(m) if matches!(m.kind(), Kind::Tree | Kind::Strelitzia) => None,
            Shape::Picture { .. }
            | Shape::Note { .. }
            | Shape::Measure { .. }
            | Shape::Text { .. }
            | Shape::Figure { .. } => None,
            Shape::Stroke { .. } | Shape::Line { .. } => {
                let lines = shape.lines();
                let tops = lines.iter();
                let tops = tops.filter_map(|l| top_within(l, from, to, lowest));
                tops.reduce(f64::min)
            }
            _ => {
                let b = shape.bounds();
                let is_under = b.min.x <= to && b.max.x >= from && b.min.y >= lowest;
                is_under.then_some(b.min.y)
            }
        }
    });
    // The floor is at nothing, and up is less than that.
    let onto = support.fold(0.0, f64::min);
    (onto - bounds.max.y).max(0.0)
}

/// The drawing with everything that stands brought down onto something.
pub(super) fn settled(drawing: &Drawing) -> Drawing {
    let mut falls: Vec<&Object> = Vec::new();
    let mut under: Vec<&Object> = Vec::new();
    for o in drawing.objects() {
        let o: &Object = o;
        if stands(o) {
            falls.push(o);
        } else if !matches!(o.traits.motion, Motion::Spring | Motion::Rope) {
            under.push(o);
        }
    }
    // Who sits goes with the seat they're on.
    let seat_of = |sitter: &Object| {
        let b = sitter.shape.bounds();
        let seats = falls.iter().filter(|o| is_seat(o) && o.id != sitter.id);
        let mut on = seats.filter(|o| o.shape.bounds().meets(&b, 0.0));
        on.next().map(|o| o.id)
    };
    let sitters: Vec<(ObjectId, ObjectId)> = falls
        .iter()
        .filter(|o| is_sitting(o))
        .filter_map(|o| Some((o.id, seat_of(o)?)))
        .collect();
    let mut order: Vec<&Object> = falls
        .iter()
        .copied()
        .filter(|o| !sitters.iter().any(|(who, _)| *who == o.id))
        .collect();
    // The lowest first, so that what's on it lands on it.
    order.sort_by(|a, b| b.shape.bounds().max.y.total_cmp(&a.shape.bounds().max.y));
    let mut settled = drawing.clone();
    let mut down: Vec<Arc<Object>> = Vec::new();
    let mut by: Vec<(ObjectId, f64)> = Vec::new();
    for o in order {
        let held: Vec<&Object> = under
            .iter()
            .copied()
            .chain(down.iter().map(|d| &**d))
            .collect();
        let far = fall(o.shape.bounds(), &held);
        let far = if far > RESTS { far } else { 0.0 };
        move_down(&mut settled, drawing, o.id, far);
        by.push((o.id, far));
        down.extend(settled.objects().iter().find(|s| s.id == o.id).cloned());
    }
    for (who, seat) in sitters {
        let far = by
            .iter()
            .find(|(id, _)| *id == seat)
            .map_or(0.0, |(_, f)| *f);
        move_down(&mut settled, drawing, who, far);
    }
    settled
}

fn move_down(settled: &mut Drawing, before: &Drawing, id: ObjectId, far: f64) {
    let Some(o) = before.get(id).filter(|_| far > 0.0) else {
        return;
    };
    let f = |p: Pt| p + pt(0.0, far);
    settled.set_shape(id, o.shape.map(f));
    settled.set_traits(id, o.traits.map(f));
    settled.set_paint(id, o.painted(f));
    settled.lead_notes(before, id, f);
}

#[cfg(test)]
mod tests {
    use super::super::tests::scene;
    use super::*;

    fn bottom(d: &Drawing, id: ObjectId) -> f64 {
        d.get(id).map_or(f64::NAN, |o| o.shape.bounds().max.y)
    }

    fn lifted(d: &Drawing, id: ObjectId, by: f64) -> Drawing {
        let mut d = d.clone();
        let before = d.clone();
        move_down(&mut d, &before, id, 1.0);
        let o = before.get(id).unwrap();
        let f = |p: Pt| p - pt(0.0, by);
        d.set_shape(id, o.shape.map(f));
        d.set_traits(id, o.traits.map(f));
        d
    }

    #[test]
    fn a_chair_in_the_air_comes_down_to_the_floor_or_onto_a_table() {
        let (play, ids) = scene(&[("chair", 0.0), ("table", 3000.0)], None);
        let drawn = play.before.clone();
        let in_the_air = lifted(&drawn, ids[0], 900.0);
        assert!(bottom(&in_the_air, ids[0]) < -800.0);
        let down = settled(&in_the_air);
        assert!(bottom(&down, ids[0]).abs() < 1.0);
        // What rests stays.
        assert_eq!(down.get(ids[1]), drawn.get(ids[1]));
    }
}
