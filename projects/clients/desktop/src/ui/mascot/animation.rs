//! Pose timing, eye movement and activity-specific keyframes.

use super::*;

pub(super) fn clamp01(x: f32) -> f32 {
    x.clamp(0., 1.)
}

pub(super) fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn frac(x: f32) -> f32 {
    x - x.floor()
}

fn eo(k: f32) -> f32 {
    1. - (1. - k).powi(3)
}

fn ei(k: f32) -> f32 {
    k * k * k
}

pub(super) fn eio(k: f32) -> f32 {
    if k < 0.5 {
        4. * k * k * k
    } else {
        1. - (-2. * k + 2.).powi(3) / 2.
    }
}

/// A repeatable pseudo-random 0..1 for a number; f64 so the fraction keeps its bits.
fn noise(n: f32) -> f32 {
    let x = ((n as f64 * 127.1 + 311.7).sin() * 43758.5453).fract();
    (if x < 0. { x + 1. } else { x }) as f32
}

fn osc(t: f32, period: f32) -> f32 {
    (t / period * TAU).sin()
}

/// Keys of (time, value, easing of the segment that ends there).
type Key = (f32, f32, fn(f32) -> f32);

fn keys(x: f32, keys: &[Key]) -> f32 {
    if x <= keys[0].0 {
        return keys[0].1;
    }
    for pair in keys.windows(2) {
        let ((t0, v0, _), (t1, v1, ease)) = (pair[0], pair[1]);
        if x <= t1 {
            return lerp(v0, v1, ease((x - t0) / (t1 - t0)));
        }
    }
    keys[keys.len() - 1].1
}

/// A blink every few seconds, sometimes a double one: 0 open, 1 shut.
fn blink(t: f32, seed: f32) -> f32 {
    let period = 4.3;
    let tt = t + seed * 1.7;
    let k = (tt / period).floor();
    let local = tt - k * period;
    let at = 0.6 + noise(k + seed) * 2.6;
    let dur = 0.17;
    let tri = |d: f32| {
        if (0. ..dur).contains(&d) {
            1. - (d / dur * 2. - 1.).abs()
        } else {
            0.
        }
    };
    let mut v = tri(local - at);
    if noise(k * 3. + seed) > 0.72 {
        v = v.max(tri(local - at - 0.3));
    }
    v
}

/// Glances: a hold, then a quick move to a new point.
fn saccade(t: f32, period: f32, seed: f32, amp: f32) -> f32 {
    let k = (t / period).floor();
    let l = t / period - k;
    let a = (noise(k - 1. + seed * 9.) * 2. - 1.) * amp;
    let b = (noise(k + seed * 9.) * 2. - 1.) * amp;
    lerp(a, b, eo(clamp01(l / 0.15)))
}

/// Darts that alternate left and right.
fn dart(t: f32, period: f32, amp: f32, seed: f32) -> f32 {
    let k = (t / period).floor();
    let l = t / period - k;
    let target = |j: f32| {
        let side = if (j as i64) & 1 == 1 { 1. } else { -1. };
        side * amp * (0.55 + 0.45 * noise(j + seed))
    };
    lerp(target(k - 1.), target(k), eo(clamp01(l / 0.18)))
}

/// Along a line from a to b, then a quick return.
fn sweep(t: f32, period: f32, a: f32, b: f32, ret: f32) -> f32 {
    let l = frac(t / period);
    if l < 1. - ret {
        lerp(a, b, l / (1. - ret))
    } else {
        lerp(b, a, eo((l - (1. - ret)) / ret))
    }
}

/// 0 along the line, a bump during the return.
fn sweep_return(t: f32, period: f32, ret: f32) -> f32 {
    let l = frac(t / period);
    if l < 1. - ret {
        0.
    } else {
        (PI * (l - (1. - ret)) / ret).sin()
    }
}

/// The ith of three stars: in one by one, out together.
fn star(l: f32, i: f32) -> f32 {
    clamp01((l - (0.1 + i * 0.18)) / 0.08) * (1. - clamp01((l - 0.84) / 0.12))
}

/// The pose at `t` seconds of the mascot's life and `ts` seconds into its activity.
pub(super) fn pose(kind: Kind, t: f32, ts: f32, seed: f32) -> Pose {
    let mut p = BASE;
    let b = blink(t, seed);
    match kind {
        // Breathes, eyes up and glancing, three motes orbit behind and before it.
        Kind::Thinking => {
            let k = osc(t, 3.2);
            p.cy = 54. + k;
            p.sx = 1. + k * 0.02;
            p.sy = 1. - k * 0.02;
            p.gy = -4.;
            p.gx = saccade(t, 2.3, seed, 4.);
            p.eye_o = 0.85 * (1. - b);
            p.orbit_o = 1.;
            p.orbit_a = t * TAU / 2.8;
            p.glow = 0.7;
        }
        // A quick bob with a squash at each landing, eyes low along a line.
        Kind::Writing => {
            let hop = (PI * frac(t / 0.42)).sin();
            let land = (1. - hop).powi(6);
            p.cy = 54. - 1.8 * hop;
            p.sy = 1. - 0.05 * land;
            p.sx = 1. + 0.05 * land;
            p.gy = 3.;
            p.gx = sweep(t, 1.5, -4., 4., 0.15);
            p.eye_o = 0.7 * (1. - b);
            p.glow = 0.72;
            p.ref_w = 1. + 0.08 * hop;
        }
        // The eyes dart, the body follows a beat later, a light sweeps the rays.
        Kind::Searching => {
            p.gx = dart(t, 0.75, 5., seed);
            p.cx = 50. + dart(t - 0.09, 0.75, 5., seed) * 0.35;
            p.eye_o = 1.08 * (1. - b * 0.8);
            p.eye_w = 1.1;
            p.ring_o = 1.;
            p.head_mix = 1.;
            p.head = t * TAU / 1.5;
            p.glow = 0.7;
        }
        // The eyes trace a line, then snap back with a blink and a nod.
        Kind::Reading => {
            let r = sweep_return(t, 2.1, 0.18);
            p.gy = 2.5;
            p.gx = sweep(t, 2.1, -4.5, 4.5, 0.18);
            p.eye_o = 0.78 * (1. - b.max(r));
            p.cy = 54. + r * 0.8;
        }
        // Eyes shut, a slow deep breath, three stars come out one by one.
        Kind::Planning => {
            let k = osc(t, 4.6);
            let l = frac(t / 3.6);
            p.cy = 55. + k * 1.4;
            p.sx = 1. + k * 0.025;
            p.sy = 1. - k * 0.025;
            p.eye_o = 0.14;
            p.glow = 0.55 + 0.2 * (k * 0.5 + 0.5);
            p.stars = [star(l, 0.), star(l, 1.), star(l, 2.)];
        }
        // Risen a little, the rays turn and pulse, the reflection shimmers.
        Kind::Running => {
            p.cy = 50. + osc(t, 1.8) * 0.6;
            p.ring_o = 1.;
            p.spin = t * TAU / 3.2;
            p.ring_r = 33. + osc(t, 0.9) * 1.3;
            p.eye_o = 0.55 * (1. - b);
            p.glow = 0.9 + 0.1 * osc(t, 0.9);
            p.ref_o = 0.9;
            p.ref_w = 1. + 0.15 * osc(t, 0.6);
        }
        // A squash, a hop clear of the horizon, a landing, happy eyes and a burst of rays.
        Kind::Done => {
            p.cy = keys(
                ts,
                &[
                    (0., 54., eio),
                    (0.12, 56.5, eio),
                    (0.38, 38., eo),
                    (0.62, 54.5, ei),
                    (0.74, 51.5, eo),
                    (0.9, 53., eio),
                ],
            );
            p.sy = keys(
                ts,
                &[
                    (0., 1., eio),
                    (0.12, 0.9, eio),
                    (0.24, 1.08, eio),
                    (0.38, 1., eio),
                    (0.6, 1., eio),
                    (0.64, 0.9, eio),
                    (0.76, 1.03, eio),
                    (0.9, 1., eio),
                ],
            );
            p.sx = 2. - p.sy;
            p.happy = keys(ts, &[(0.08, 0., eio), (0.28, 1., eio)]);
            p.eye_w = 1.15;
            p.gy = -1.;
            p.ring_o = keys(ts, &[(0.34, 0., eio), (0.4, 1., eio), (1., 0., eio)]);
            p.ring_r = keys(ts, &[(0.36, 26., eio), (1., 46., eo)]);
            p.glow = keys(ts, &[(0., 0.6, eio), (0.4, 1., eio), (1.4, 0.8, eio)]);
        }
        // A shiver, then it sets, greys out and its lids grow heavy.
        Kind::Failed => {
            let shiver = if ts < 0.35 {
                (ts * TAU * 13.).sin() * 2.2 * (1. - ts / 0.35)
            } else {
                0.
            };
            p.cx = 50. + shiver;
            p.cy = keys(ts, &[(0.3, 54., eio), (1., 66., eio)]);
            p.desat = keys(ts, &[(0.15, 0., eio), (0.8, 1., eio)]);
            p.glow = keys(ts, &[(0.1, 0.6, eio), (0.8, 0.12, eio)]);
            p.sad = keys(ts, &[(0.05, 0., eio), (0.3, 1., eio)]);
            p.eye_o = keys(ts, &[(0.05, 1., eio), (0.3, 0.6, eio)]);
            p.gy = keys(ts, &[(0.2, 0., eio), (0.6, 2.5, eio)]);
            p.ref_o = keys(ts, &[(0.3, 0.5, eio), (1., 0.15, eio)]);
        }
    }
    p
}
