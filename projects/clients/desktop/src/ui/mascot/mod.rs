//! Sundown: the mascot of duskcode, one for each subagent. A small sun half set on its
//! horizon, with two eyes and a faint reflection: the name of the app made visible. Every
//! activity is told by its own rhythm, done hops clear of the horizon and failed sets below
//! it. Ported from the owner's prototype (`dusk_notes/mascot/prototype.html`): one pose
//! function in units of a 100-wide box, drawn as rounded quads under one rectangular clip.

use std::{
    f32::consts::{PI, TAU},
    hash::{DefaultHasher, Hash, Hasher},
    time::Instant,
};

use dusk_client_ui::agents::AgentActivity;
use dusk_protocol::thread::AgentState;
use gpui_kit::*;

mod animation;
mod paint;
use animation::{clamp01, eio, lerp, pose};
use paint::paint;
/// The side of the box in `unit`s, the size the callers have laid out for.
const SIDE: f32 = 22.;
/// The sun's radius in box units.
const R: f32 = 24.;
/// A new activity blends in from the last pose over this long.
const BLEND: f32 = 0.28;
/// Done and failed have played and hold still after this long.
const SETTLED: f32 = 1.4;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Thinking,
    Writing,
    Searching,
    Reading,
    Planning,
    Running,
    Done,
    Failed,
}

impl Kind {
    fn of(state: &AgentState) -> Self {
        match state {
            AgentState::Thinking => Self::Thinking,
            AgentState::Writing => Self::Writing,
            AgentState::Tool(name) => match AgentActivity::of_tool(name) {
                AgentActivity::Searching => Self::Searching,
                AgentActivity::Reading => Self::Reading,
                AgentActivity::Planning => Self::Planning,
                AgentActivity::Thinking => Self::Thinking,
                AgentActivity::Writing => Self::Writing,
                AgentActivity::Running => Self::Running,
            },
            AgentState::Done => Self::Done,
            AgentState::Failed => Self::Failed,
        }
    }

    /// Played once, then still.
    fn once(self) -> bool {
        matches!(self, Self::Done | Self::Failed)
    }
}

/// Everything that moves, in box units (0..100) or 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    cx: f32,
    cy: f32,
    sx: f32,
    sy: f32,
    eye_o: f32,
    eye_w: f32,
    gx: f32,
    gy: f32,
    happy: f32,
    sad: f32,
    glow: f32,
    desat: f32,
    ring_r: f32,
    ring_o: f32,
    spin: f32,
    head: f32,
    head_mix: f32,
    orbit_o: f32,
    orbit_a: f32,
    stars: [f32; 3],
    ref_o: f32,
    ref_w: f32,
}

const BASE: Pose = Pose {
    cx: 50.,
    cy: 54.,
    sx: 1.,
    sy: 1.,
    eye_o: 1.,
    eye_w: 1.,
    gx: 0.,
    gy: 0.,
    happy: 0.,
    sad: 0.,
    glow: 0.6,
    desat: 0.,
    ring_r: 34.,
    ring_o: 0.,
    spin: 0.,
    head: 0.,
    head_mix: 0.,
    orbit_o: 0.,
    orbit_a: 0.,
    stars: [0.; 3],
    ref_o: 0.5,
    ref_w: 1.,
};

impl Pose {
    fn blend(&self, to: &Pose, k: f32) -> Pose {
        let l = |a: f32, b: f32| lerp(a, b, k);
        Pose {
            cx: l(self.cx, to.cx),
            cy: l(self.cy, to.cy),
            sx: l(self.sx, to.sx),
            sy: l(self.sy, to.sy),
            eye_o: l(self.eye_o, to.eye_o),
            eye_w: l(self.eye_w, to.eye_w),
            gx: l(self.gx, to.gx),
            gy: l(self.gy, to.gy),
            happy: l(self.happy, to.happy),
            sad: l(self.sad, to.sad),
            glow: l(self.glow, to.glow),
            desat: l(self.desat, to.desat),
            ring_r: l(self.ring_r, to.ring_r),
            ring_o: l(self.ring_o, to.ring_o),
            spin: l(self.spin, to.spin),
            head: l(self.head, to.head),
            head_mix: l(self.head_mix, to.head_mix),
            orbit_o: l(self.orbit_o, to.orbit_o),
            orbit_a: l(self.orbit_a, to.orbit_a),
            stars: [0, 1, 2].map(|i| l(self.stars[i], to.stars[i])),
            ref_o: l(self.ref_o, to.ref_o),
            ref_w: l(self.ref_w, to.ref_w),
        }
    }
}

/// What a mascot keeps between frames: when it was born and began its activity, and the
/// pose it was last drawn in, which a new activity blends from.
struct Memory {
    kind: Kind,
    born: Instant,
    since: Instant,
    from: Option<Pose>,
    last: Pose,
}

/// The pose to draw now; asks for the next frame while it moves, on the ticks every loop
/// of the window shares, so mascots and rings side by side cost one redraw per tick.
fn frame(kind: Kind, seed: f32, window: &mut Window, cx: &mut App) -> Pose {
    let now = cx.background_executor().now();
    let still = cx.reduce_motion();
    window.with_global_id("sundown".into(), |id, window| {
        window.with_element_state(id, |memory: Option<Memory>, window| {
            let mut memory = memory.unwrap_or(Memory {
                kind,
                born: now,
                since: now,
                from: None,
                last: BASE,
            });
            if memory.kind != kind {
                memory.from = Some(memory.last);
                memory.kind = kind;
                memory.since = now;
            }
            // Wrapped so the clock keeps its precision; the jump comes once an hour.
            let t = (now - memory.born).as_secs_f32() % 3600. + seed * 3.1;
            let (mut ts, mut k) = ((now - memory.since).as_secs_f32(), 1.);
            if still {
                ts = SETTLED;
            } else {
                k = clamp01(ts / BLEND);
            }
            // A shot takes longer than a hop, so the screenshot tool names the moment itself.
            #[cfg(feature = "screenshot")]
            if let Ok(Ok(ms)) = std::env::var("DUSK_MASCOT").map(|ms| ms.parse::<f32>()) {
                (ts, k) = (ms / 1000., 1.);
            }
            let mut p = pose(kind, if still { seed * 3.1 } else { t }, ts, seed);
            match memory.from {
                Some(from) if k < 1. => p = from.blend(&p, eio(k)),
                _ => memory.from = None,
            }
            memory.last = p;
            let moving = !kind.once() || ts < SETTLED || memory.from.is_some();
            if moving && !still {
                crate::ui::looping::ask_frame(window, cx);
            }
            (p, memory)
        })
    })
}

/// The mascot in a box `unit` * 22 pixels wide; `color` is the agent's, worn by the sun.
/// The `id` keeps its memory between frames and seeds its blinks and glances, so mascots
/// side by side do not move in step.
pub fn render(
    id: impl Into<ElementId>,
    state: &AgentState,
    color: Hsla,
    unit: f32,
) -> impl IntoElement {
    let id = id.into();
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    let seed = (hasher.finish() % 4096) as f32 / 1024.;
    let kind = Kind::of(state);
    // The covers that shape the eyes must hide what is under them, so the sun is opaque.
    let tint = Rgba::from(Hsla { a: 1., ..color });
    div().id(id).flex_none().size(px(SIDE * unit)).child(
        canvas(
            move |_, window, cx| frame(kind, seed, window, cx),
            move |bounds, pose, window, _| paint(&pose, tint, bounds, window),
        )
        .size_full(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 8] = [
        Kind::Thinking,
        Kind::Writing,
        Kind::Searching,
        Kind::Reading,
        Kind::Planning,
        Kind::Running,
        Kind::Done,
        Kind::Failed,
    ];

    // Done and failed stop asking for frames once settled, so they must not move after.
    #[::core::prelude::v1::test]
    fn poses_are_finite_and_done_and_failed_settle() {
        for kind in KINDS {
            for step in 0..400 {
                let t = step as f32 * 0.037;
                let p = pose(kind, t + 2.5, t, 1.3);
                let fields = [p.cx, p.cy, p.sx, p.sy, p.eye_o, p.gx, p.gy, p.glow];
                assert!(fields.iter().all(|v| v.is_finite()), "{kind:?} at {t}");
            }
            if kind.once() {
                let settled = pose(kind, 7., SETTLED, 1.3);
                assert_eq!(settled, pose(kind, 31., SETTLED + 9., 0.4), "{kind:?}");
            }
        }
    }
}
