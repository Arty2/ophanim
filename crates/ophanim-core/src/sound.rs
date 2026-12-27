//! The sounds of what happens over the drawing, made here rather than played from files: noise
//! and tones, as a WAV for Windows to play.

use crate::body::Horn;
use crate::events::{Event, Kind, LASTS};
use crate::hand::hash;

/// Samples a second: enough for rain and thunder.
const RATE: u32 = 22_050;
/// How loud all of it is, of the most: it accompanies.
const LOUD: f64 = 0.5;
/// How long after its flash thunder is heard, seconds.
const THUNDERS: f64 = 0.25;

const TURN: f64 = std::f64::consts::TAU;

/// What's heard of `events` from now on, for as long as one lasts; `None` if they're silent. It
/// can be played over and over.
pub fn wav(events: &[Event]) -> Option<Vec<u8>> {
    let heard: Vec<&Event> = events.iter().filter(|e| is_heard(e.kind)).collect();
    if heard.is_empty() {
        return None;
    }
    let long = (LASTS * f64::from(RATE)) as usize;
    let mut sum = vec![0.0; long];
    for e in heard {
        let much = e.strength.sqrt().min(1.6);
        for (i, v) in voice(e, long).into_iter().enumerate() {
            let mut then = *e;
            then.age += i as f64 / f64::from(RATE);
            sum[i] += v * much * then.presence();
        }
    }
    Some(file(&sum))
}

/// What's heard once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    Horn(Horn),
    /// A dog's.
    Bark,
    /// A cat's.
    Hiss,
}

/// How it sounds.
pub fn call(call: Call) -> Vec<u8> {
    match call {
        Call::Horn(kind) => horn(kind),
        Call::Bark => bark(),
        Call::Hiss => hiss(),
    }
}

/// A short tone that goes up and falls again, rough at its edges.
fn bark() -> Vec<u8> {
    const LONG: f64 = 0.3;
    let mut rough = Noise::new(5);
    let mut turn = 0.0;
    let sample = |i: usize| {
        let t = i as f64 / f64::from(RATE);
        let part = t / LONG;
        let pitch = 210.0 + 330.0 * (1.0 - (part * 1.25).min(1.0)).powi(2);
        turn += pitch * TURN / f64::from(RATE);
        let tones = (1..=7).map(|k| (turn * f64::from(k)).sin() / f64::from(k).powf(0.7));
        let loud = (t * 90.0).min(1.0) * (1.0 - part).max(0.0).powf(1.3);
        loud * (0.42 * tones.sum::<f64>() + 1.6 * rough.below(1800.0))
    };
    let many = (LONG * f64::from(RATE)) as usize;
    file(&(0..many).map(sample).collect::<Vec<_>>())
}

/// Air through teeth.
fn hiss() -> Vec<u8> {
    const LONG: f64 = 0.85;
    let (mut all, mut deep) = (Noise::new(9), Noise::new(9));
    let sample = |i: usize| {
        let t = i as f64 / f64::from(RATE);
        let part = t / LONG;
        let loud = (t * 22.0).min(1.0) * (1.0 - part).max(0.0).sqrt();
        // Only what's high.
        0.8 * loud * (all.below(9000.0) - deep.below(2600.0))
    };
    let many = (LONG * f64::from(RATE)) as usize;
    file(&(0..many).map(sample).collect::<Vec<_>>())
}

/// A car's horn, or a bicycle's bell: once.
fn horn(horn: Horn) -> Vec<u8> {
    let long = match horn {
        Horn::Car => 0.65,
        Horn::Bicycle => 1.0,
    };
    let sample = |i: usize| {
        let t = i as f64 / f64::from(RATE);
        let tone = |pitch: f64| (t * pitch * TURN).sin();
        match horn {
            Horn::Car => {
                // Two reeds a third apart, twice.
                let is_on = |from: f64, to: f64| {
                    ((t - from) * 90.0).clamp(0.0, 1.0) * ((to - t) * 60.0).clamp(0.0, 1.0)
                };
                let reed = |pitch: f64| {
                    let tones = (1..=6).map(|k| tone(pitch * f64::from(k)) / f64::from(k).sqrt());
                    tones.sum::<f64>()
                };
                0.16 * (reed(415.0) + reed(523.0)) * (is_on(0.0, 0.2) + is_on(0.28, 0.62))
            }
            Horn::Bicycle => {
                // The hammer hits a few times, and it rings on.
                let hits = (0..8).map(|k| fading(t - 0.045 * f64::from(k), 6.0));
                let ring = tone(2240.0) + 0.6 * tone(2275.0) + 0.35 * tone(4630.0);
                0.13 * hits.sum::<f64>() * ring * ((long - t) * 8.0).min(1.0)
            }
        }
    };
    let many = (long * f64::from(RATE)) as usize;
    file(&(0..many).map(sample).collect::<Vec<_>>())
}

fn is_heard(kind: Kind) -> bool {
    !matches!(kind, Kind::Snow | Kind::Fog)
}

fn file(samples: &[f64]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    // Whole numbers, one channel.
    out.extend([1, 0, 1, 0]);
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for v in samples {
        // Many at once are pressed together rather than cut off.
        let v = (v * LOUD).tanh();
        out.extend(((v * f64::from(i16::MAX)) as i16).to_le_bytes());
    }
    out
}

/// Noise that lets through what's below a pitch.
#[derive(Debug)]
struct Noise {
    seed: u64,
    low: f64,
    lower: f64,
}

impl Noise {
    fn new(seed: u64) -> Self {
        Self {
            seed,
            low: 0.0,
            lower: 0.0,
        }
    }

    fn below(&mut self, pitch: f64) -> f64 {
        self.seed = self.seed.wrapping_add(1);
        let by = 1.0 - (-TURN * pitch / f64::from(RATE)).exp();
        self.low += (hash(self.seed) * 2.0 - 1.0 - self.low) * by;
        self.lower += (self.low - self.lower) * by;
        self.lower
    }
}

/// From 1 on and quieter by the time, `seconds` after it began; nothing before.
fn fading(seconds: f64, fast: f64) -> f64 {
    if seconds < 0.0 {
        0.0
    } else {
        (seconds * 200.0).min(1.0) * (-seconds * fast).exp()
    }
}

/// Short sounds that come again and again: which one it is and how long ago it began, for the
/// last few of `every` seconds each.
fn again(age: f64, every: f64, seed: u64) -> impl Iterator<Item = (u64, f64)> {
    let now = (age / every) as u64;
    (now.saturating_sub(2)..=now).map(move |i| {
        let late = hash(seed ^ i << 8) * 0.8;
        (seed ^ i << 8, age - (i as f64 + late) * every)
    })
}

/// What one of them sounds like, from its age on.
fn voice(e: &Event, long: usize) -> Vec<f64> {
    let mut noise = Noise::new(e.seed);
    let mut deep = Noise::new(e.seed ^ 0xff);
    let sample = |i: usize| {
        let t = e.age + i as f64 / f64::from(RATE);
        let tone = |pitch: f64, since: f64| (since * pitch * TURN).sin();
        let slow = |fast: f64| 0.5 + 0.5 * (t * fast + (t * fast * 0.37).sin()).sin();
        match e.kind {
            Kind::Rain => {
                let drops: f64 = again(t, 0.07, e.seed)
                    .map(|(k, since)| {
                        0.1 * fading(since, 90.0) * tone(1500.0 + 2500.0 * hash(k), since)
                    })
                    .sum();
                0.9 * (noise.below(6000.0) - deep.below(500.0)) + drops
            }
            Kind::Thunderstorm => {
                let rain = 0.7 * noise.below(5000.0);
                let rolls = 0.5 + 0.5 * (t * 9.0).sin() * (t * 5.3).sin();
                let thunder = fading(e.since_strike(t) - THUNDERS, 1.7) * rolls;
                rain + 14.0 * thunder * deep.below(110.0)
            }
            Kind::Earthquake => 16.0 * deep.below(55.0) * (0.6 + 0.4 * slow(7.0)),
            Kind::Wind => {
                let gust = slow(1.1);
                2.2 * noise.below(260.0 + 700.0 * gust) * (0.25 + 0.75 * gust)
            }
            Kind::Night => again(t, 0.9, e.seed)
                .map(|(_, since)| {
                    let chirps = ((since * 26.0 * TURN).sin() * 3.0).clamp(0.0, 1.0);
                    let is_on = (0.0..0.32).contains(&since);
                    0.09 * chirps * f64::from(u8::from(is_on)) * tone(4100.0, since)
                })
                .sum(),
            Kind::Fireworks => {
                let crackles = noise.below(2600.0);
                let bangs = deep.below(300.0);
                again(t, 0.8, e.seed)
                    .map(|(k, since)| {
                        let up = 0.05 * fading(since, 3.0) * tone(700.0 + 500.0 * hash(k), since);
                        let up = if since < 0.45 { up } else { 0.0 };
                        let after = since - 0.45;
                        up + 5.0 * bangs * fading(after, 9.0) + 1.5 * crackles * fading(after, 3.5)
                    })
                    .sum()
            }
            Kind::Flood => 3.0 * noise.below(420.0 + 260.0 * slow(2.3)) + 2.0 * deep.below(130.0),
            Kind::ZeroGravity => {
                let hum = tone(110.0, t) + tone(165.4, t) * slow(0.9) + tone(220.7, t) * slow(0.6);
                0.07 * hum
            }
            Kind::Confetti => {
                let pop = 3.0 * fading(t, 14.0) * noise.below(1800.0);
                let rustles = 0.25 * (noise.below(7000.0) - deep.below(2500.0)) * slow(4.0);
                pop + rustles
            }
            Kind::Bubbles => again(t, 0.22, e.seed)
                .map(|(k, since)| {
                    let pitch = 380.0 + 700.0 * hash(k) + 2400.0 * since;
                    0.16 * fading(since, 26.0) * tone(pitch, since)
                })
                .sum(),
            Kind::Stars => again(t, 0.5, e.seed)
                .map(|(k, since)| {
                    // Of five tones that go together.
                    let tones = [1046.5, 1174.7, 1318.5, 1568.0, 1760.0];
                    let pitch = tones[(hash(k ^ 3) * 5.0) as usize % 5];
                    0.08 * fading(since, 3.2)
                        * (tone(pitch, since) + 0.4 * tone(2.0 * pitch, since))
                })
                .sum(),
            Kind::Fire => {
                let roars = 2.6 * deep.below(170.0 + 120.0 * slow(3.1)) * (0.6 + 0.4 * slow(5.3));
                let hiss = 0.12 * noise.below(3800.0);
                let crackles: f64 = again(t, 0.11, e.seed)
                    .filter(|(k, _)| hash(k ^ 9) < 0.45)
                    .map(|(k, since)| 5.0 * hash(k ^ 5) * fading(since, 160.0) * hiss)
                    .sum();
                roars + 0.5 * hiss + 2.0 * crackles
            }
            Kind::Tsunami => {
                // It's heard before it's there.
                let near = (t / 2.5).min(1.0) * (1.0 - ((t - 5.0) / 6.0).clamp(0.0, 0.75));
                let rumbles = 9.0 * deep.below(80.0) * (0.7 + 0.3 * slow(3.0));
                near * (rumbles + 2.6 * noise.below(900.0 + 900.0 * slow(1.7)))
            }
            Kind::Tornado => {
                let turns = 0.5 + 0.5 * (t * 5.5).sin();
                let howls = 3.4 * noise.below(230.0 + 330.0 * slow(0.8) + 90.0 * turns);
                (t / 2.0).min(1.0) * (0.75 + 0.25 * turns) * (howls + 6.0 * deep.below(70.0))
            }
            Kind::Snow | Kind::Fog => 0.0,
        }
    };
    (0..long).map(sample).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Kind; 16] = [
        Kind::Earthquake,
        Kind::Rain,
        Kind::Thunderstorm,
        Kind::Snow,
        Kind::Wind,
        Kind::Fog,
        Kind::Night,
        Kind::Fireworks,
        Kind::Flood,
        Kind::ZeroGravity,
        Kind::Confetti,
        Kind::Bubbles,
        Kind::Stars,
        Kind::Fire,
        Kind::Tsunami,
        Kind::Tornado,
    ];

    fn samples(wav: &[u8]) -> Vec<f64> {
        let pair = |b: &[u8]| f64::from(i16::from_le_bytes([b[0], b[1]])) / f64::from(i16::MAX);
        wav[44..].chunks_exact(2).map(pair).collect()
    }

    #[test]
    fn everything_is_heard_but_never_too_loud() {
        for kind in ALL {
            let Some(wav) = wav(&[Event::new(kind, 5, 1.0, true)]) else {
                assert!(matches!(kind, Kind::Snow | Kind::Fog));
                continue;
            };
            assert_eq!(&wav[..4], b"RIFF");
            let size = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
            assert_eq!(wav.len(), 44 + size);
            let heard = samples(&wav);
            assert_eq!(heard.len(), (LASTS * f64::from(RATE)) as usize);
            let loud = (heard.iter().map(|v| v * v).sum::<f64>() / heard.len() as f64).sqrt();
            assert!((0.004..0.35).contains(&loud), "{kind:?}: {loud}");
            let most = heard.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
            assert!((0.02..0.98).contains(&most), "{kind:?}: {most}");
        }
    }

    #[test]
    fn a_horn_a_bell_a_bark_and_a_hiss_are_heard_and_end() {
        let horns = [Horn::Car, Horn::Bicycle].map(Call::Horn);
        for kind in horns.into_iter().chain([Call::Bark, Call::Hiss]) {
            let heard = samples(&call(kind));
            let most = heard.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
            assert!((0.1..0.98).contains(&most), "{kind:?}: {most}");
            assert!(heard[heard.len() - 20..].iter().all(|v| v.abs() < 0.03));
        }
    }

    #[test]
    fn it_ends_in_silence_with_its_event() {
        let wav = wav(&[Event::new(Kind::Rain, 5, 1.0, false)]).unwrap();
        let heard = samples(&wav);
        assert!(heard[heard.len() - 50..].iter().all(|v| v.abs() < 0.01));
        assert!(super::wav(&[]).is_none());
    }
}
