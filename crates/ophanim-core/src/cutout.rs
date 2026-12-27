//! Removing a plain background: what has one color around a picture's edges becomes clear, from
//! there inwards. What's of the same color inside something stays.

/// How far from a color still counts as it, of 255: that much noise a JPEG has.
const NEAR: i32 = 28;
/// At least this part of a picture's edge must have one color, or it's no plain background.
const PLAIN: f64 = 0.5;
/// The least and the most of a picture that can be background.
const SOME: std::ops::RangeInclusive<f64> = 0.01..=0.995;
/// How many pixels deep what's left is mixed with the background.
const MIXED: usize = 2;

type Rgba = [u8; 4];

/// Makes the background of a picture this wide clear. Its pixels are red, green, blue and how
/// solid, not multiplied. `false` if it has no plain one; nothing's changed then.
pub fn cut_out(pixels: &mut [Rgba], wide: usize) -> bool {
    if wide == 0 || pixels.is_empty() || !pixels.len().is_multiple_of(wide) {
        return false;
    }
    let high = pixels.len() / wide;
    let rows = (0..high).flat_map(|y| [y * wide, y * wide + wide - 1]);
    let edge = || {
        rows.clone()
            .chain(0..wide)
            .chain((high - 1) * wide..high * wide)
    };
    let Some(color) = plain(edge().map(|i| pixels[i])) else {
        return false;
    };
    // How many pixels from the background each is, counted as far as they're mixed with it.
    let mut depth = vec![u8::MAX; pixels.len()];
    let mut next = Vec::new();
    let is_it = |p: Rgba| is_near(p, color) || is_clear(p);
    for i in edge() {
        if depth[i] != 0 && is_it(pixels[i]) {
            depth[i] = 0;
            next.push(i);
        }
    }
    let mut cut = Vec::new();
    while let Some(i) = next.pop() {
        cut.push(i);
        for i in beside(i, wide, high) {
            if depth[i] != 0 && is_it(pixels[i]) {
                depth[i] = 0;
                next.push(i);
            }
        }
    }
    if !SOME.contains(&(cut.len() as f64 / pixels.len() as f64)) {
        return false;
    }
    let mut rim = Vec::new();
    let mut from = std::mem::take(&mut cut);
    for deep in 1..=MIXED as u8 {
        let mut reached = Vec::new();
        for i in from {
            for i in beside(i, wide, high) {
                if depth[i] == u8::MAX {
                    depth[i] = deep;
                    reached.push(i);
                }
            }
        }
        rim.extend(&reached);
        from = reached;
    }
    let was: Vec<(usize, Rgba)> = rim
        .into_iter()
        .map(|i| (i, unmixed(pixels, &depth, i, wide, high, color)))
        .collect();
    for (p, _) in pixels.iter_mut().zip(&depth).filter(|(_, d)| **d == 0) {
        *p = [0; 4];
    }
    for (i, p) in was {
        pixels[i] = p;
    }
    true
}

/// The color most of these have, if it's most by far.
fn plain(edge: impl Iterator<Item = Rgba> + Clone) -> Option<[u8; 3]> {
    let mut counts = std::collections::HashMap::<[u8; 3], usize>::new();
    let mut all = 0;
    for p in edge.clone() {
        all += 1;
        if !is_clear(p) {
            *counts.entry([p[0] >> 4, p[1] >> 4, p[2] >> 4]).or_default() += 1;
        }
    }
    let (most, _) = counts.into_iter().max_by_key(|(color, n)| (*n, *color))?;
    let middle = most.map(|v| (v << 4) + 8);
    let of = |near: [u8; 3]| {
        edge.clone()
            .filter(move |p| !is_clear(*p) && is_near(*p, near))
    };
    let mut sum = [0u64; 3];
    let mut n = 0;
    for p in of(middle) {
        n += 1;
        for (sum, v) in sum.iter_mut().zip(p) {
            *sum += u64::from(v);
        }
    }
    let color = sum.map(|v| (v / u64::max(n, 1)) as u8);
    (of(color).count() as f64 >= f64::from(all) * PLAIN).then_some(color)
}

fn is_near(p: Rgba, color: [u8; 3]) -> bool {
    (0..3).all(|i| (i32::from(p[i]) - i32::from(color[i])).abs() <= NEAR)
}

fn is_clear(p: Rgba) -> bool {
    p[3] < 16
}

/// The pixels at the four sides of one.
fn beside(i: usize, wide: usize, high: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % wide, i / wide);
    let sides = [
        (x > 0).then(|| i - 1),
        (x + 1 < wide).then_some(i + 1),
        (y > 0).then(|| i.wrapping_sub(wide)),
        (y + 1 < high).then_some(i + wide),
    ];
    sides.into_iter().flatten()
}

/// A pixel at the rim without the background it's mixed with: as clear as it's near to that, of
/// what's further inside.
fn unmixed(
    pixels: &[Rgba],
    depth: &[u8],
    i: usize,
    wide: usize,
    high: usize,
    color: [u8; 3],
) -> Rgba {
    let p = pixels[i];
    let away =
        |p: Rgba| -> [f64; 3] { std::array::from_fn(|k| f64::from(p[k]) - f64::from(color[k])) };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (x, y) = (i % wide, i / wide);
    let reach = MIXED + 1;
    let across = x.saturating_sub(reach)..=(x + reach).min(wide - 1);
    let down = y.saturating_sub(reach)..=(y + reach).min(high - 1);
    // The nearest that's all its own; a thin line has none, and its middle stands in for it.
    let own = down
        .flat_map(|y| across.clone().map(move |x| (x, y)))
        .filter(|(u, v)| depth[v * wide + u] > depth[i])
        .min_by_key(|(u, v)| {
            let far = u.abs_diff(x).pow(2) + v.abs_diff(y).pow(2);
            (std::cmp::Reverse(depth[v * wide + u]), far)
        });
    let own = own.map_or(p, |(x, y)| pixels[y * wide + x]);
    let whole = away(own);
    let long = dot(whole, whole);
    let part = if long > 0.0 {
        dot(away(p), whole) / long
    } else {
        1.0
    };
    if part >= 1.0 {
        return p;
    }
    let solid = (f64::from(p[3]) * part.max(0.0)).round() as u8;
    [own[0], own[1], own[2], solid]
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: usize = 40;
    const WHITE: Rgba = [250, 250, 248, 255];
    const RED: Rgba = [200, 30, 40, 255];

    /// A ring on white, soft at its edges, with noise as from a JPEG.
    fn ring() -> Vec<Rgba> {
        let at = |i: usize| {
            let (x, y) = ((i % WIDE) as f64 - 19.5, (i / WIDE) as f64 - 19.5);
            let far = x.hypot(y);
            let part = (14.5 - far).clamp(0.0, 1.0) * (far - 6.5).clamp(0.0, 1.0);
            let noise = (i * 7 % 11) as f64 - 5.0;
            std::array::from_fn(|k| {
                let mixed = f64::from(WHITE[k]) * (1.0 - part) + f64::from(RED[k]) * part;
                if k == 3 {
                    255
                } else {
                    (mixed + noise).clamp(0.0, 255.0) as u8
                }
            })
        };
        (0..WIDE * WIDE).map(at).collect()
    }

    #[test]
    fn what_is_around_goes_and_what_is_inside_stays() {
        let mut p = ring();
        assert!(cut_out(&mut p, WIDE));
        let at = |x: usize, y: usize| p[y * WIDE + x];
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(20, 2)[3], 0);
        // On the ring, and in the hole.
        assert_eq!(at(20, 9)[3], 255);
        assert_eq!(at(20, 20)[3], 255);
        // Nothing of the white is left at its outside.
        for (i, p) in p.iter().enumerate() {
            let (x, y) = ((i % WIDE) as f64 - 19.5, (i / WIDE) as f64 - 19.5);
            if x.hypot(y) > 11.0 && p[3] > 0 {
                assert!(p[1] < 60, "{i} {p:?}");
            }
        }
        assert!(p.iter().any(|p| (40..215).contains(&p[3])));
    }

    #[test]
    fn it_does_nothing_to_what_has_no_plain_background() {
        // All kinds of colors, as of a room.
        let mut busy: Vec<Rgba> = (0..WIDE * WIDE)
            .map(|i| {
                [
                    (i * 37 % 256) as u8,
                    (i * 91 % 256) as u8,
                    (i * 53 % 256) as u8,
                    255,
                ]
            })
            .collect();
        let was = busy.clone();
        assert!(!cut_out(&mut busy, WIDE));
        assert_eq!(busy, was);
        // Nothing would be left of it, or it's gone already.
        assert!(!cut_out(&mut vec![WHITE; WIDE * WIDE], WIDE));
        assert!(!cut_out(&mut vec![[0; 4]; WIDE * WIDE], WIDE));
        let mut done = ring();
        assert!(cut_out(&mut done, WIDE) && !cut_out(&mut done, WIDE));
        assert!(!cut_out(&mut [], WIDE) && !cut_out(&mut [WHITE; 3], 2));
        assert!(!cut_out(&mut [WHITE], 1));
    }

    #[test]
    fn someone_who_stands_on_the_edge_is_kept() {
        let mut p: Vec<Rgba> = (0..WIDE * WIDE)
            .map(|i| {
                if (12..28).contains(&(i % WIDE)) && i / WIDE > 10 {
                    RED
                } else {
                    WHITE
                }
            })
            .collect();
        assert!(cut_out(&mut p, WIDE));
        assert_eq!(p[39 * WIDE + 20], RED);
        assert_eq!(p[39 * WIDE + 2][3], 0);
        assert_eq!(p.iter().filter(|p| p[3] == 255).count(), 16 * 29);
    }
}
