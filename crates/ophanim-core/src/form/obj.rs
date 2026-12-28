//! OBJ files: text, a corner or a side a line. Only those are read: whatever other files it
//! names stay closed.

use super::{MOST_READ, Raw, Wrong, is_z_up};
use crate::mesh::Spot;

pub(super) fn read(data: &[u8]) -> Result<Raw, Wrong> {
    let mut raw = Raw::default();
    let mut read = 0;
    let mut whole = Vec::new();
    for line in data.split(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        // A line may go on in the next, but not a remark: it may end with a folder's name.
        let is_remark = whole.is_empty() && line.first() == Some(&b'#');
        if let Some(start) = line.strip_suffix(b"\\").filter(|_| !is_remark) {
            whole.extend_from_slice(start);
            whole.push(b' ');
            continue;
        }
        let joined;
        let line = if whole.is_empty() {
            line
        } else {
            whole.extend_from_slice(line);
            joined = std::mem::take(&mut whole);
            &joined
        };
        // Names may be in any encoding, but they aren't read.
        let is_told = matches!(line.trim_ascii_start(), [b'v' | b'f', b' ' | b'\t', ..]);
        if !is_told {
            if line.first() == Some(&b'#') && raw.unit.is_none() {
                raw.unit = unit(line);
            }
            continue;
        }
        let Ok(text) = std::str::from_utf8(line) else {
            continue;
        };
        let mut words = text.split_ascii_whitespace();
        if words.next() == Some("v") {
            let mut number = || words.next().and_then(|w| w.parse::<f64>().ok());
            // One that can't be read keeps its place, and its sides are left out.
            let spot = [number(), number(), number()].map(|v| v.unwrap_or(f64::NAN));
            raw.spots.push(spot);
            read += 1;
        } else {
            let corner = |word: &str| {
                let n: i64 = word.split('/').next()?.parse().ok()?;
                // Below nothing they're counted from the last.
                let at = if n < 0 {
                    raw.spots.len() as i64 + n
                } else {
                    n - 1
                };
                u32::try_from(at).ok()
            };
            let side: Option<Vec<u32>> = words
                .take_while(|w| !w.starts_with('#'))
                .map(corner)
                .collect();
            if let Some(side) = side.filter(|s| s.len() >= 3) {
                read += side.len();
                raw.sides.push(side);
            }
        }
        if read > MOST_READ {
            return Err(Wrong::TooLarge);
        }
    }
    if raw.sides.is_empty() {
        return Err(if raw.spots.is_empty() {
            Wrong::Unreadable
        } else {
            Wrong::Empty
        });
    }
    let used: Vec<Spot> = raw
        .sides
        .iter()
        .flatten()
        .filter_map(|c| raw.spots.get(*c as usize).copied())
        .collect();
    let is_z_up = is_z_up(&used);
    for spot in &mut raw.spots {
        let [x, y, z] = *spot;
        // With z up, one looks along y.
        *spot = if is_z_up { [x, -y, z] } else { [x, z, y] };
    }
    Ok(raw)
}

/// The unit some programs say in a remark: `# File units = millimeters`.
fn unit(remark: &[u8]) -> Option<f64> {
    let text = std::str::from_utf8(remark).ok()?.to_ascii_lowercase();
    let (_, rest) = text.split_once("unit")?;
    let units = [
        ("millimet", 0.1),
        ("centimet", 1.0),
        ("inch", 2.54),
        ("feet", 30.48),
        ("meter", 100.0),
        ("metre", 100.0),
    ];
    let mut units = units.into_iter();
    units
        .find(|(name, _)| rest.contains(name))
        .map(|(_, unit)| unit)
}
