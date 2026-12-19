//! The header stays quiet at rest, deepens while working and holds amber for input.
use std::time::Duration;

use gpui_kit::{component::ActiveTheme, *};

use crate::ui::looping;
use crate::workspace::Workspace;

/// Time for the working sky to gain one step of brightness.
const DUSK_INTERVAL: f32 = 15. * 60.;
/// How long the star shows after a turn ends.
const STAR: Duration = Duration::from_millis(1600);

/// Whether the sky is drawn at all; Appearance can switch it off.
pub fn shown(cx: &App) -> bool {
    crate::ui::theme::prefs(cx).sky
}

#[derive(Clone, Copy)]
pub enum Sky {
    Idle,
    Working(f32),
    Waiting,
}

pub fn state(ws: &Workspace, cx: &App) -> Option<Sky> {
    if !shown(cx) {
        return None;
    }
    let Some(chat) = ws.shown_chat() else {
        return Some(Sky::Idle);
    };
    if !chat.questions.is_empty() || chat.shown_approval(ws.approval_shown).is_some() {
        return Some(Sky::Waiting);
    }
    let seconds = if chat.working {
        chat.span(chat.activity_boundaries.len())
            .map_or(0., |(began, _)| {
                dusk_protocol::system::now_ms().saturating_sub(began).max(0) as f32 / 1000.
            })
    } else {
        let Some(first) = chat
            .agents
            .values()
            .filter(|agent| agent.working())
            .map(|agent| agent.started_at)
            .min()
        else {
            return Some(Sky::Idle);
        };
        dusk_protocol::system::now_ms().saturating_sub(first).max(0) as f32 / 1000.
    };
    Some(Sky::Working((seconds / DUSK_INTERVAL).min(2.)))
}

pub fn glow(state: Sky) -> Background {
    let color = match state {
        Sky::Idle => hsla(0.71, 0.52, 0.62, 0.055),
        Sky::Waiting => hsla(0.085, 0.82, 0.61, 0.17),
        Sky::Working(late) => hsla((264. - late * 12.) / 360., 0.68, 0.62, 0.14 + late * 0.035),
    };
    linear_gradient(
        90.,
        linear_color_stop(color.opacity(0.), 0.22),
        linear_color_stop(color, 1.),
    )
}

pub fn stars(state: Sky, cx: &App) -> impl IntoElement {
    let dark = cx.theme().is_dark();
    let moving = matches!(state, Sky::Working(_)) && !cx.reduce_motion();
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            if bounds.size.width < px(80.) || bounds.size.height < px(18.) {
                return;
            }
            let meteor = (moving && dark && bounds.size.width >= px(180.))
                .then(meteor)
                .flatten();
            let phase = if moving {
                if meteor.is_some() {
                    looping::ask_frame(window, cx);
                } else {
                    looping::ask_redraw(2, window, cx);
                }
                looping::phase(Duration::from_secs(36), std::time::Instant::now())
            } else {
                0.
            };
            paint_field(bounds, state, dark, phase, window);
            if let Some(meteor) = meteor {
                paint_meteor(bounds, meteor, window);
            }
        },
    )
    .absolute()
    .inset_0()
}

// Each star owns a horizontal slot. A stable seed keeps the field in place
// through redraws, while new slots appear as the window grows.
fn sample(mut seed: u32) -> f32 {
    seed = (seed ^ (seed >> 16)).wrapping_mul(0x7feb352d);
    seed = (seed ^ (seed >> 15)).wrapping_mul(0x846ca68b);
    (seed ^ (seed >> 16)) as f32 / u32::MAX as f32
}

fn paint_field(bounds: Bounds<Pixels>, state: Sky, dark: bool, phase: f32, window: &mut Window) {
    let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Bounds::new(
            bounds.origin + point(px(x - width / 2.), px(y - height / 2.)),
            size(px(width), px(height)),
        )
    };
    let (strength, hues) = match state {
        Sky::Idle => (0.62, [0.61, 0.72, 0.94]),
        Sky::Working(late) => (0.86 + late * 0.07, [0.60, 0.72, 0.89]),
        Sky::Waiting => (0.72, [0.72, 0.98, 0.085]),
    };
    let haze = |window: &mut Window, area: Bounds<Pixels>, blur: f32, color: Hsla| {
        window.paint_drop_shadows(
            area,
            (area.size.height / 2.).into(),
            &[BoxShadow {
                color,
                blur_radius: px(blur),
                offset: point(px(0.), px(0.)),
                spread_radius: px(0.),
                inset: false,
            }],
        );
    };
    let angle = phase * std::f32::consts::TAU;
    // Overlapping banks of light, feathered before either end of the free space.
    if dark && w >= 220. {
        for (i, (x, y)) in [(0.32, 0.84), (0.54, 0.48), (0.73, 0.08)]
            .into_iter()
            .enumerate()
        {
            let drift = (angle * 2. + i as f32 * 2.).sin() * 0.055;
            haze(
                window,
                rect(w * x, h * (y + drift), w * 0.23, h * 0.56),
                h * 0.98,
                hsla(hues[i], 0.84, 0.63, 0.39 * strength),
            );
        }
    }
    // A ribbon of distant dust and a sparser foreground of bright stars.
    for (layer, spacing) in [(0, 9.), (1, 38.)] {
        for slot in 0..(w / spacing) as u32 {
            let seed = 41 + layer * 10000 + slot * 5;
            let x = spacing * (slot as f32 + 0.15 + sample(seed) * 0.7);
            let edge = (x.min(w - x) / 40.).min(1.);
            let near = layer == 1;
            let y = if near {
                6. + sample(seed + 1) * (h - 12.)
            } else {
                let band = 0.53 + (x / w * 6. - 1.4).cos() * 0.22;
                h * (band + (sample(seed + 1) + sample(seed + 2) - 1.) * 0.62)
            };
            if y < 2. || y > h - 2. {
                continue;
            }
            // One flare per six slots, with room between neighbouring groups.
            let flare = near && h >= 30. && slot % 6 == 1 + (sample(slot / 6 + 17) * 3.99) as u32;
            let tint = hues[(seed as usize / 5) % 3];
            let wave =
                (angle * (5. + (slot % 5) as f32) + sample(seed + 3) * std::f32::consts::TAU).cos();
            let brightness = if near {
                0.75 + 0.24 * wave
            } else {
                0.13 + sample(seed + 4) * 0.32
            };
            let alpha = strength * edge * brightness;
            let color = hsla(tint, 0.78, if dark { 0.91 } else { 0.32 }, alpha);
            let radius = if flare {
                1.25
            } else if near {
                0.85
            } else {
                0.5
            };
            if flare {
                haze(
                    window,
                    rect(x, y, 6., 6.),
                    7.,
                    hsla(tint, 0.93, 0.72, alpha * 0.85),
                );
                for (direction, dx, dy) in [
                    (90., 1_f32, 0_f32),
                    (270., -1., 0.),
                    (0., 0., 1.),
                    (180., 0., -1.),
                ] {
                    let reach = (3.6 + 2.4 * sample(seed + 4) + wave) * (1. + 0.32 * dy.abs());
                    let ray = rect(
                        x + dx * reach / 2.,
                        y + dy * reach / 2.,
                        1. + dx.abs() * reach,
                        1. + dy.abs() * reach,
                    );
                    window.paint_quad(fill(
                        ray,
                        linear_gradient(
                            direction,
                            linear_color_stop(color, 0.),
                            linear_color_stop(color.opacity(0.), 1.),
                        ),
                    ));
                }
            }
            window.paint_quad(
                fill(rect(x, y, radius * 2., radius * 2.), color).corner_radii(px(radius)),
            );
        }
    }
}

/// How often the sky looks for a meteor.
const METEOR_EVERY: i64 = 11_000;
/// A small one: how long it flies, and how long its trail takes to go out.
const SMALL: (f32, f32, f32) = (320., 0., 440.);
/// The needles a small one's trail is laid from.
const SMALL_PARTS: usize = 12;
/// A great one crosses the sky in half a second; its trail hangs there for a moment,
/// as the eye keeps it, and only then goes out.
const GREAT: (f32, f32, f32) = (560., 60., 820.);
/// One meteor in so many is a great one.
const GREAT_ONE_IN: u32 = 24;
/// The shells its flame is laid from; enough that it reads as one stroke of light.
const METEOR_PARTS: usize = 18;
/// The steps one side of a shell's outline is drawn in.
const METEOR_STEPS: usize = 30;
/// How wide the tail is against the head, before it thins to nothing.
const METEOR_TAIL: f32 = 0.26;

/// One meteor at one moment.
#[derive(Clone, Copy)]
struct Meteor {
    /// Where it enters at the top, as a share of the width.
    from: f32,
    /// A great one: -1 when it flies right from the left edge, 1 when it flies left.
    dir: f32,
    /// A great one: how steeply it falls, in radians below level; shallow, so the trail
    /// is long. A small one: how far it leans off straight down, either way.
    angle: f32,
    /// How far it goes: a great one as a share of the width, a small one of the height.
    run: f32,
    /// How much of the way the head has gone, and how much of the trail is left.
    flown: f32,
    left: f32,
    /// How much of the flame at the head still burns: all of it in flight, none after.
    head: f32,
    /// One in a few crosses the whole sky, wider and brighter.
    great: bool,
}

/// A falling star, now and then, on a shallow path of its own each time: nearly always a
/// small one, a short white scratch downward and aside; rarely a great one that crosses the whole
/// sky at once and leaves its trail hanging for a moment. The clock picks the moments and the paths, so nothing has to be
/// remembered.
fn meteor() -> Option<Meteor> {
    let now = dusk_protocol::system::now_ms();
    let seed = ((now / METEOR_EVERY) as u32).wrapping_mul(2_654_435_761);
    let at = (now % METEOR_EVERY) as f32;
    // The screenshot tool cannot wait for the sky: it names the moment itself.
    #[cfg(feature = "screenshot")]
    let (seed, at) = match std::env::var("DUSK_METEOR").map(|at| at.parse()) {
        // A great one, or with `DUSK_METEOR_SMALL` a small one, or with
        // `DUSK_METEOR_LEFT` a great one from the left.
        Ok(Ok(at)) if std::env::var("DUSK_METEOR_SMALL").is_ok() => (3 * 4001, at),
        Ok(Ok(at)) if std::env::var("DUSK_METEOR_LEFT").is_ok() => (6 * GREAT_ONE_IN, at),
        Ok(Ok(at)) => (3 * GREAT_ONE_IN, at),
        _ => (seed, at),
    };
    // About one window in three has one, nearly always a small one.
    if !seed.is_multiple_of(3) {
        return None;
    }
    let unit = |shift: u32| (seed / shift % 1000) as f32 / 1000.;
    let great = (seed / 3).is_multiple_of(GREAT_ONE_IN);
    let (flight, hold, fade) = if great { GREAT } else { SMALL };
    if at >= flight + hold + fade {
        return None;
    }
    // It slows a little as it burns up.
    let gone = (at / flight).min(1.);
    // A great one comes in from either edge, half the time each.
    let from_left = great && !(seed / 11).is_multiple_of(2);
    Some(Meteor {
        from: match (great, from_left) {
            (true, true) => 0.01,
            (true, false) => 0.99,
            _ => 0.1 + unit(3) * 0.85,
        },
        dir: if from_left { -1. } else { 1. },
        // A small one leans either way off straight down, up to forty degrees.
        angle: (if great { 4.5 } else { unit(3000) * 80. - 40. }).to_radians(),
        run: if great { 0.95 } else { 0.45 + unit(7) * 0.5 },
        flown: 1. - (1. - gone) * (1. - gone),
        left: 1. - ((at - flight - hold) / fade).clamp(0., 1.),
        head: 1. - ((at - flight) / 90.).clamp(0., 1.),
        great,
    })
}

/// A small one: a short white scratch of light, downward and a little aside, gone almost
/// before it is seen. Needles laid from its point, each longer than the last, so it is
/// bright at the point and thins to nothing behind with no joint.
fn paint_small(bounds: Bounds<Pixels>, meteor: Meteor, window: &mut Window) {
    let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let (aside, down) = meteor.angle.sin_cos();
    let start = (
        bounds.origin.x.as_f32() + meteor.from * width,
        bounds.origin.y.as_f32() + 2.,
    );
    let run = meteor.run * (height - 8.) / down;
    let head = (
        start.0 + aside * run * meteor.flown,
        start.1 + down * run * meteor.flown,
    );
    // Its trail is short: half its way at most, and it goes out from the far end.
    let trail = (run * meteor.flown).min(run * 0.5) * (0.3 + 0.7 * meteor.left);
    let needle = |reach: f32, wide: f32, color: Hsla, window: &mut Window| {
        let mut path = PathBuilder::fill();
        path.move_to(point(
            px(head.0 + down * wide / 2.),
            px(head.1 - aside * wide / 2.),
        ));
        path.line_to(point(
            px(head.0 - aside * trail * reach),
            px(head.1 - down * trail * reach),
        ));
        path.line_to(point(
            px(head.0 - down * wide / 2.),
            px(head.1 + aside * wide / 2.),
        ));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    let white = hsla(0.6, 0.18, 0.97, 1.);
    for part in 1..=SMALL_PARTS {
        let reach = part as f32 / SMALL_PARTS as f32;
        needle(reach, 4., white.opacity(0.025 * meteor.left), window);
        needle(reach, 1.4, white.opacity(0.2 * meteor.left), window);
    }
}

fn paint_meteor(bounds: Bounds<Pixels>, meteor: Meteor, window: &mut Window) {
    if !meteor.great {
        return paint_small(bounds, meteor, window);
    }
    let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let (sin, cos) = meteor.angle.sin_cos();
    // It burns out inside the sky, glow and all: never lower than the header's foot.
    let run = (meteor.run * width).min((height - 14.) / sin);
    let (left, top) = (bounds.origin.x.as_f32(), bounds.origin.y.as_f32());
    let start = (left + meteor.from * width, top + 2.);
    let head = (
        start.0 - meteor.dir * cos * run * meteor.flown,
        start.1 + sin * run * meteor.flown,
    );
    // The trail reaches back to where it came in, then goes out from that end.
    let trail = run * meteor.flown * (0.25 + 0.75 * meteor.left);
    // How wide the flame is at its widest, and the glow around it.
    let (flame, glow) = (4., 13.);
    // Nothing of the body shows, only the flame round it, and the flame has one shape:
    // a drop. It comes to a rounded nose, is widest a little way back, then narrows
    // without a corner into a thin tail that goes on for the whole trail. It is drawn
    // as shells of that shape laid over each other from the same nose, each wider,
    // longer and bluer than the last: white-hot at the core, blue at the skin, and no
    // shell ends in an edge, so the light has no joints.
    let shell = |long: f32, wide: f32, color: Hsla, window: &mut Window| {
        // A shell is never shorter than its own head, or the drop would be cut off.
        let long = long.max(wide * 6.);
        let half = |back: f32| {
            let widest = wide * 0.55;
            let body = if back < widest {
                (1. - ((widest - back) / widest).powi(2)).max(0.).powf(0.6)
            } else {
                // The narrowing takes several widths, as a flame's does: no waist.
                let past = (back - widest) / (wide * 3.2);
                METEOR_TAIL + (1. - METEOR_TAIL) / (1. + past * past)
            };
            // Once it has burned up only the trail is left: the head sinks into it.
            let thin = METEOR_TAIL * (back / (wide * 0.5)).min(1.).sqrt();
            let body = thin + (body - thin) * meteor.head;
            wide / 2. * body * (1. - back / long).max(0.).powf(0.8)
        };
        let at = |back: f32, side: f32| {
            let across = half(back) * side;
            point(
                px(head.0 + meteor.dir * (cos * back + sin * across)),
                px(head.1 - sin * back + cos * across),
            )
        };
        // More steps near the nose, where the outline turns; few along the tail.
        let back = |step: usize| long * (step as f32 / METEOR_STEPS as f32).powf(2.4);
        let mut path = PathBuilder::fill();
        path.move_to(at(0., 1.));
        for step in 1..=METEOR_STEPS {
            path.line_to(at(back(step), 1.));
        }
        for step in (1..METEOR_STEPS).rev() {
            path.line_to(at(back(step), -1.));
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    for part in 0..METEOR_PARTS {
        let share = (part + 1) as f32 / METEOR_PARTS as f32;
        let blue = (share * 2.2).min(1.);
        let color = hsla(0.6, blue, 1. - blue * 0.38, 1.);
        // The glow around it, wide and all but unseen, then the flame itself.
        shell(
            trail * share,
            glow * (0.35 + 0.65 * share),
            color.opacity(0.012 * meteor.left),
            window,
        );
        let strength = (0.05 + 0.2 * (1. - share)) * meteor.left;
        shell(
            trail * share.powf(1.5),
            flame * (0.25 + 0.75 * share),
            color.opacity(strength),
            window,
        );
    }
    // The core: white-hot, a quarter of the way back.
    for part in 1..=6 {
        let white = hsla(0.6, 0.2, 0.98, 0.26 * meteor.left);
        shell(trail * part as f32 * 0.045, flame * 0.45, white, window);
    }
}

/// A star that brightens and fades once, just after the shown chat's turn ended.
pub fn star(ws: &Workspace, cx: &App) -> Option<impl IntoElement + use<>> {
    if cx.reduce_motion() {
        return None;
    }
    let ended = ws.shown_chat()?.finished_at?;
    if ended.elapsed() > STAR {
        return None;
    }
    let accent = cx.theme().success;
    let id = SharedString::from(format!("star-{:?}", ended));
    Some(div().text_color(accent).child("\u{2726}").with_animation(
        id,
        Animation::new(STAR).with_easing(crate::ui::motion::ease_in_out),
        |star, delta| star.opacity((delta * std::f32::consts::PI).sin()),
    ))
}
