//! The header lights up only while the current chat or one of its agents works.
mod moonlight;

use std::time::{Duration, Instant};

use gpui_kit::{component::ActiveTheme, *};

use crate::ui::looping::{self, Loop};
use crate::ui::theme::SkyStyle;
use crate::workspace::Workspace;

/// Time for the working sky to gain one step of brightness.
const DUSK_INTERVAL: f32 = 15. * 60.;

/// Whether the sky is drawn at all; Appearance can switch it off.
pub fn chosen(ws: &Workspace, cx: &App) -> (bool, SkyStyle) {
    use dusk_protocol::theme::SkyMode;
    let local = crate::ui::theme::prefs(cx);
    match ws.status.sky {
        SkyMode::Local => (local.sky, local.sky_style),
        SkyMode::Off => (false, local.sky_style),
        SkyMode::Minimalist => (true, SkyStyle::Minimalist),
        SkyMode::Enchanted => (true, SkyStyle::Enchanted),
    }
}

#[derive(Clone, Copy)]
pub enum Sky {
    Working(f32),
    Waiting,
}

pub fn state(ws: &Workspace, cx: &App) -> Option<Sky> {
    if !chosen(ws, cx).0 {
        return None;
    }
    let chat = ws.shown_chat()?;
    if !chat.questions.is_empty() || chat.shown_approval(ws.approval_shown).is_some() {
        return Some(Sky::Waiting);
    }
    let seconds = if chat.working {
        chat.span(chat.activity_boundaries.len())
            .map_or(0., |(began, _)| {
                dusk_protocol::system::now_ms().saturating_sub(began).max(0) as f32 / 1000.
            })
    } else {
        let first = chat
            .agents
            .values()
            .filter(|agent| agent.working())
            .map(|agent| agent.started_at)
            .min()?;
        dusk_protocol::system::now_ms().saturating_sub(first).max(0) as f32 / 1000.
    };
    Some(Sky::Working((seconds.floor() / DUSK_INTERVAL).min(2.)))
}

/// Keep the last working tint through the exit, then drop the canvas entirely.
pub fn field(
    state: Option<Sky>,
    window: &mut Window,
    cx: &mut App,
) -> Option<crate::ui::motion::Shown<f32>> {
    let light = match state {
        Some(Sky::Working(light)) => Some(light),
        _ => None,
    };
    crate::ui::motion::linger(
        "working-sky",
        light,
        (Duration::from_millis(380), Duration::from_millis(420)),
        window,
        cx,
    )
}

pub fn glow(late: f32, opacity: f32) -> Background {
    let color = hsla(
        (264. - late * 12.) / 360.,
        0.68,
        0.62,
        (0.14 + late * 0.035) * opacity,
    );
    linear_gradient(
        90.,
        linear_color_stop(color.opacity(0.), 0.22),
        linear_color_stop(color, 1.),
    )
}

// Include the first three four-point stars even on a short turn.
fn star_count(late: f32) -> usize {
    8 + (late.min(1.) * 10.).round() as usize
}

pub fn stars(ws: &Workspace, late: f32, window: &mut Window, cx: &mut App) -> Div {
    // This clock lives as long as the visible sky, including its fade-out.
    let rise = *window
        .use_keyed_state("sky-rise", cx, |_, _| Instant::now())
        .read(cx);
    scene(late, chosen(ws, cx).1, Some(rise), cx)
}

pub(crate) fn preview(style: SkyStyle, cx: &App) -> Div {
    scene(0., style, None, cx)
}

fn scene(late: f32, style: SkyStyle, rise: Option<Instant>, cx: &App) -> Div {
    let preview = rise.is_none();
    let out = star_count(late);
    let dark = cx.theme().is_dark();
    let moving = !preview && !cx.reduce_motion();
    let backdrop = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            if bounds.size.width < px(80.) || bounds.size.height < px(18.) {
                return;
            }
            let meteor = (moving && bounds.size.width >= px(180.))
                .then(meteor)
                .flatten();
            let now = std::time::Instant::now();
            let phase = if moving {
                if meteor.is_some() {
                    looping::ask_frame(window, cx);
                }
                // The foreground stars already drive the regular animation ticks.
                looping::phase(Duration::from_secs(36), now)
            } else {
                0.
            };
            if style == SkyStyle::Enchanted {
                let orbit = rise.filter(|_| moving).map_or(moonlight::ZENITH, |start| {
                    now.duration_since(start).as_secs_f32()
                });
                moonlight::paint(bounds, late, dark, phase, orbit, preview, window);
            }
            if let Some(meteor) = meteor {
                paint_meteor(bounds, meteor, dark, window);
            }
        },
    )
    .absolute()
    .inset_0();
    let mut sky = div().absolute().inset_0().overflow_hidden().child(backdrop);
    for index in 0..out {
        let seed = (index as u32).wrapping_mul(2_654_435_761);
        let x = 0.05 + (seed % 1000) as f32 / 1000. * 0.88;
        let y = 0.15 + (seed / 1000 % 1000) as f32 / 1000. * 0.7;
        let beat = 1800 + (seed % 1700) as u64;
        let shape = star_shape(seed, dark).left(relative(x)).top(relative(y));
        if !moving {
            sky = sky.child(shape.opacity(0.72));
            continue;
        }
        sky = sky.child(
            shape
                .looping(Duration::from_millis(beat), move |star, delta| {
                    let floor = if dark { 0.3 } else { 0.46 };
                    let shine = floor + 0.5 * (delta * std::f32::consts::TAU).sin().abs();
                    star.opacity(shine)
                })
                .breathing(),
        );
    }
    sky
}

/// One star: a soft point in a haze, and on the larger ones four short rays that thin
/// out to nothing. A rare one leans a little to blue, green or red.
fn star_shape(seed: u32, dark: bool) -> Div {
    // Light stars on a dark header; on a light theme they are drawn in ink instead.
    let (light, soft) = (0.87, 0.92);
    let color = if dark {
        match seed / 7 % 9 {
            0 => hsla(0.6, 0.55, light, 1.),
            1 => hsla(0.42, 0.4, light, 1.),
            2 => hsla(0.99, 0.55, light, 1.),
            _ => hsla(0.12, 0.6, soft, 1.),
        }
    } else {
        match seed % 4 {
            0 => hsla(0.64, 0.70, 0.33, 1.),
            1 => hsla(0.075, 0.88, 0.35, 1.),
            _ => hsla(0.71, 0.56, 0.39, 1.),
        }
    };
    let large = seed.is_multiple_of(3);
    let core = if large { 2. } else { 1.5 };
    let reach = if large { 5. } else { 0. };
    let side = core + reach * 2.;
    let middle = reach + core / 2. - 0.5;
    let haze = BoxShadow {
        color: color.opacity(if dark { 0.55 } else { 0.25 }),
        offset: point(px(0.), px(0.)),
        blur_radius: px(if large { 5. } else { 3. }),
        spread_radius: px(0.5),
        inset: false,
    };
    let mut star = div().absolute().size(px(side)).child(
        div()
            .absolute()
            .left(px(reach))
            .top(px(reach))
            .size(px(core))
            .rounded_full()
            .bg(color.opacity(0.9))
            .shadow(vec![haze]),
    );
    if !large {
        return star;
    }
    // Each ray starts at the point and fades away from it: angle, left, top, wide, tall.
    let rays = [
        (90., reach + core, middle, reach, 1.),
        (270., 0., middle, reach, 1.),
        (0., middle, 0., 1., reach),
        (180., middle, reach + core, 1., reach),
    ];
    for (angle, left, top, wide, tall) in rays {
        star = star.child(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(wide))
                .h(px(tall))
                .bg(linear_gradient(
                    angle,
                    linear_color_stop(color.opacity(0.7), 0.),
                    linear_color_stop(color.opacity(0.), 1.),
                )),
        );
    }
    star
}

/// How often the sky looks for a meteor.
const METEOR_EVERY: i64 = 5_000;
const SMALL_PARTS: usize = 12;
const GREAT_ONE_IN: u32 = 14;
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
    // Vary the onset within each slot, leaving room for the entire wake.
    let at = (now % METEOR_EVERY) as f32 - moonlight::sample(seed ^ 7) * 3500.;
    // The screenshot tool cannot wait for the sky: it names the moment itself.
    #[cfg(feature = "screenshot")]
    let (seed, at) = match std::env::var("DUSK_METEOR").map(|at| at.parse()) {
        // A great one, or with `DUSK_METEOR_SMALL` a small one, or with
        // `DUSK_METEOR_LEFT` a great one from the left.
        Ok(Ok(at)) if std::env::var("DUSK_METEOR_SMALL").is_ok() => (3 * 4001, at),
        Ok(Ok(at)) if std::env::var("DUSK_METEOR_LEFT").is_ok() => (3 * GREAT_ONE_IN, at),
        Ok(Ok(at)) => (6 * GREAT_ONE_IN, at),
        _ => (seed, at),
    };
    // About one window in three has one, nearly always a small one.
    if !seed.is_multiple_of(3) {
        return None;
    }
    flight(seed, at)
}

// A repeatable path throughout a pass. Independent samples keep angle,
// duration and direction unrelated even for the rare large meteors.
fn flight(seed: u32, at: f32) -> Option<Meteor> {
    let unit = |salt| moonlight::sample(seed ^ salt);
    let great = (seed / 3).is_multiple_of(GREAT_ONE_IN);
    let from_left = !(seed / 11).is_multiple_of(2);
    let duration = if great {
        215. + unit(1) * 125.
    } else {
        145. + unit(1) * 145.
    };
    let fade = if great {
        520. + unit(2) * 290.
    } else {
        100. + unit(2) * 145.
    };
    if at <= 0. || at >= duration + fade {
        return None;
    }
    let t = (at / duration).min(1.);
    // Weak drag during luminous flight, then the wake dissipates in place.
    let drag = 0.035 + 0.09 * unit(3);
    let age = ((at - duration) / fade).max(0.);
    let ignition = (t / 0.115).min(1.);
    let head = ((1. - t) / 0.16).min(1.);
    let afterglow = (1. - age).powi(2);
    Some(Meteor {
        from: if great {
            if from_left { 0.01 } else { 0.99 }
        } else {
            0.13 + 0.74 * unit(4)
        },
        dir: if from_left { -1. } else { 1. },
        angle: if great {
            1.8 + unit(5) * 9.2
        } else {
            unit(5) * 134. - 67.
        }
        .to_radians(),
        run: if great {
            0.62 + unit(6) * 0.35
        } else {
            0.48 + unit(6) * 0.38
        },
        flown: t + drag * t * (1. - t),
        left: ignition * afterglow * (0.46 + 0.54 * head),
        head,
        great,
    })
}

/// A small one: a short white scratch of light, downward and a little aside, gone almost
/// before it is seen. Needles laid from its point, each longer than the last, so it is
/// bright at the point and thins to nothing behind with no joint.
fn paint_small(bounds: Bounds<Pixels>, meteor: Meteor, dark: bool, window: &mut Window) {
    let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let (aside, down) = meteor.angle.sin_cos();
    let start = (
        bounds.origin.x.as_f32() + meteor.from * width,
        bounds.origin.y.as_f32() + 2.,
    );
    let room = width
        * if aside > 0. {
            1. - meteor.from
        } else {
            meteor.from
        };
    let run = (meteor.run * (height - 8.) / down).min((room - 3.) / aside.abs().max(0.001));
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
    let white = if dark {
        hsla(0.6, 0.18, 0.97, 1.)
    } else {
        hsla(0.65, 0.65, 0.4, 1.)
    };
    for part in 1..=SMALL_PARTS {
        let reach = part as f32 / SMALL_PARTS as f32;
        needle(reach, 4., white.opacity(0.025 * meteor.left), window);
        needle(reach, 1.4, white.opacity(0.2 * meteor.left), window);
    }
}

fn paint_meteor(bounds: Bounds<Pixels>, meteor: Meteor, dark: bool, window: &mut Window) {
    if !meteor.great {
        return paint_small(bounds, meteor, dark, window);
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
    let trail = (run * meteor.flown).min(run * 0.64) * (0.56 + 0.44 * meteor.left);
    // How wide the flame is at its widest, and the glow around it.
    let (flame, glow) = (2.2, 7.);
    // Nothing of the body shows, only the flame round it, and the flame has one shape:
    // a drop. It comes to a rounded nose, is widest a little way back, then narrows
    // without a corner into a thin tail that goes on for the whole trail. It is drawn
    // as shells of that shape laid over each other from the same nose, each wider,
    // longer and bluer than the last: white-hot at the core, blue at the skin, and no
    // shell ends in an edge, so the light has no joints.
    let shell = |long: f32, wide: f32, color: Hsla, window: &mut Window| {
        // A shell is never shorter than its own head, or the drop would be cut off.
        let long = long.max(wide * 6.).min(run * meteor.flown);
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
        let color = if dark {
            hsla(0.6, blue, 1. - blue * 0.38, 1.)
        } else {
            hsla(0.65, 0.73, 0.32 + blue * 0.25, 1.)
        };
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
        let white = hsla(0.6, 0.2, 0.98, 0.26 * meteor.left * meteor.head);
        shell(trail * part as f32 * 0.045, flame * 0.45, white, window);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fast_passes_leave_a_fading_wake_after_small_stars_are_gone() {
        let mut great = 0;
        for i in 1..=140 {
            let seed = 3 * i;
            if super::flight(seed, 100.).unwrap().great {
                great += 1;
                let wake = super::flight(seed, 350.).unwrap();
                assert_eq!(wake.head, 0.);
                assert!(wake.left > super::flight(seed, 600.).unwrap().left);
            } else {
                assert!(super::flight(seed, 550.).is_none());
            }
        }
        assert_eq!(great, 10);
    }

    #[test]
    fn meteors_cross_at_different_angles_and_burn_out_in_flight() {
        for multiplier in [3, 3 * super::GREAT_ONE_IN] {
            let mut positive = false;
            let mut negative = false;
            let mut angles = std::collections::BTreeSet::new();
            for index in 1..=64 {
                let seed = index * multiplier;
                let start = super::flight(seed, 20.).unwrap();
                if start.great != (multiplier > 3) {
                    continue;
                }
                let direction = if start.great { start.dir } else { start.angle };
                positive |= direction > 0.;
                negative |= direction < 0.;
                angles.insert(start.angle.to_degrees() as i32);
                let mut last = start;
                for ms in (21..1500).step_by(5) {
                    let Some(next) = super::flight(seed, ms as f32) else {
                        break;
                    };
                    assert!(next.flown >= last.flown && next.flown <= 1.);
                    assert_eq!(next.angle, start.angle);
                    if next.flown == 1.0 {
                        assert_eq!(next.head, 0.);
                        assert!(next.left <= last.left);
                    }
                    last = next;
                }
                assert!(last.left < 0.001);
                assert!(super::flight(seed, 1500.).is_none());
            }
            assert!(positive && negative && angles.len() >= 6);
        }
    }

    #[test]
    fn short_turns_already_have_three_accent_stars() {
        let large = (0..super::star_count(0.))
            .filter(|&i| (i as u32).wrapping_mul(2_654_435_761).is_multiple_of(3))
            .count();
        assert_eq!(large, 3);
        assert_eq!(super::star_count(1.), 18);
        assert_eq!(super::star_count(2.), 18);
    }
}
