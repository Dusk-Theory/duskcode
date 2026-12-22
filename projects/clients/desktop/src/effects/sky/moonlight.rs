//! The moving layers behind the original foreground stars.
use gpui_kit::*;

// Each star owns a horizontal slot. A stable seed keeps the field in place
// through redraws, while new slots appear as the window grows.
pub(super) fn sample(mut seed: u32) -> f32 {
    seed = (seed ^ (seed >> 16)).wrapping_mul(0x7feb352d);
    seed = (seed ^ (seed >> 15)).wrapping_mul(0x846ca68b);
    (seed ^ (seed >> 16)) as f32 / u32::MAX as f32
}

pub(super) const ZENITH: f32 = 105.;
const PERIOD: f32 = 240.;

// Trace the upper half of an ellipse once, then stay below the horizon.
// Both endpoints clear the entire disc before the clock wraps.
fn moon_position(seconds: f32) -> (f32, f32) {
    let t = (seconds % PERIOD / (2. * ZENITH)).min(1.);
    let (sin, cos) = (t * std::f32::consts::PI).sin_cos();
    (0.5 - 0.465 * cos, 1.29 - 0.91 * sin)
}

// The ribbon undulates in place so the points of light keep their bearings.
fn ribbon(x: f32, angle: f32) -> f32 {
    0.58 + 0.17 * (x * 12. - 2.4 + 0.5 * angle.sin()).sin()
        + 0.075 * (x * 18. + 0.7 * (2. * angle).cos()).cos()
}

fn crescent(center: Point<Pixels>, radius: f32, dark: bool, window: &mut Window) {
    let at = |x: f32, y: f32| center + point(px(x * radius), px(y * radius));
    // Both arcs share their tips. The hollow stays transparent over the nebula.
    let mut moon = PathBuilder::fill();
    let tip = at(-0.15, -0.99);
    moon.move_to(tip);
    moon.cubic_bezier_to(at(-0.72, 0.69), at(-0.96, -0.86), at(-1.28, 0.11));
    moon.cubic_bezier_to(at(0.98, 0.16), at(-0.15, 1.27), at(0.83, 0.99));
    moon.cubic_bezier_to(tip, at(0.18, 0.58), at(-0.62, -0.19));
    moon.close();
    if let Ok(path) = moon.build() {
        let (rim, light) = if dark {
            (hsla(0.63, 0.98, 0.82, 1.), hsla(0.12, 1., 0.96, 1.))
        } else {
            (hsla(0.705, 0.65, 0.31, 1.), hsla(0.632, 0.71, 0.58, 1.))
        };
        window.paint_path(
            path,
            linear_gradient(
                140.,
                linear_color_stop(rim, 0.),
                linear_color_stop(light, 0.74),
            ),
        );
    }
}

// Long, tapered veils cross behind the moon. A few finer filaments trace the folds.
fn veils(bounds: Bounds<Pixels>, angle: f32, opacity: f32, dark: bool, window: &mut Window) {
    let w = bounds.size.width.as_f32();
    let h = bounds.size.height.as_f32();
    const STEPS: usize = 44;
    for (start, end, offset, hue) in [
        (0.055, 0.64, 0.0, 0.59),
        (0.23, 0.84, 1.8, 0.76),
        (0.46, 0.96, 3.8, 0.55),
    ] {
        let mut spine = [(0., 0., 0.); STEPS + 1];
        for (i, p) in spine.iter_mut().enumerate() {
            let u = i as f32 / STEPS as f32;
            let x = start + (end - start) * u;
            let wave = (u * 6.8 + offset + angle.sin() * 0.65).sin();
            let y = ribbon(x, angle) + 0.19 * wave + 0.07 * (u * 11. + offset + angle).sin();
            *p = (
                w * x,
                h * y,
                h * (u * std::f32::consts::PI).sin().max(0.) * (0.78 + 0.22 * wave),
            );
        }
        for (spread, alpha) in [
            (0.23, 0.036),
            (0.14, 0.052),
            (0.075, 0.073),
            (0.032, 0.093),
            (0.011, 0.18),
        ] {
            let at = |(x, y, t): (f32, f32, f32), side: f32| {
                bounds.origin + point(px(x), px(y + t * spread * side))
            };
            let mut path = PathBuilder::fill();
            path.move_to(at(spine[0], 0.));
            for p in &spine[1..] {
                path.line_to(at(*p, 0.22));
            }
            for p in spine[1..STEPS].iter().rev() {
                path.line_to(at(*p, -1.));
            }
            path.close();
            if let Ok(path) = path.build() {
                // Pearl highlight along the fold, with a deeper lavender shadow beneath.
                let ink = if dark {
                    hsla(hue, 0.92, 0.79, alpha * opacity)
                } else if spread <= 0.032 {
                    hsla(0.12, 0.85, 0.99, alpha * opacity * 3.4)
                } else {
                    hsla(hue, 0.68, 0.46, alpha * opacity * 1.6)
                };
                window.paint_path(path, ink);
            }
        }
    }
}

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    late: f32,
    dark: bool,
    phase: f32,
    orbit: f32,
    preview: bool,
    window: &mut Window,
) {
    let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Bounds::new(
            bounds.origin + point(px(x - width / 2.), px(y - height / 2.)),
            size(px(width), px(height)),
        )
    };
    let angle = phase * std::f32::consts::TAU;
    let strength = 0.88 + late * 0.06;
    let halo = |window: &mut Window, area: Bounds<Pixels>, blur: f32, color: Hsla| {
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
    let (x, y) = moon_position(orbit);
    let (moon_x, moon_y) = (w * x, h * y);
    let radius = (h * 0.255).min(13.5);
    let moon = (w >= 320. || (preview && w >= 120.)) && moon_y - radius < h;

    if w >= 160. {
        let clouds = if dark {
            [
                (0.23, 0.76, 0.635, 0.66),
                (0.43, 0.32, 0.64, 0.85),
                (0.59, 0.8, 0.735, 0.64),
                (0.76, 0.25, 0.58, 0.51),
            ]
        } else {
            [
                (0.23, 0.76, 0.57, 0.56),
                (0.43, 0.32, 0.665, 0.70),
                (0.59, 0.8, 0.966, 0.45),
                (0.76, 0.25, 0.082, 0.62),
            ]
        };
        for (x, y, hue, alpha) in clouds {
            halo(
                window,
                rect(w * x, h * y, w * 0.22, h * 0.89),
                h * 0.78,
                hsla(hue, 0.84, if dark { 0.53 } else { 0.70 }, alpha * strength),
            );
        }
        let count = (w / 24.).ceil().clamp(7., 48.) as u32;
        for i in 0..count {
            let t = (i as f32 + 0.5) / count as f32;
            let x = t * w;
            let density = (std::f32::consts::PI * t).sin().powi(2);
            let y = h * ribbon(t, angle);
            let tint = 0.65 + 0.076 * (9. * t + angle).sin();
            let size = 0.16 + 0.15 * sample(i + 370);
            halo(
                window,
                rect(x, y, w / count as f32 * 1.65, h * size),
                h * 0.36,
                if dark {
                    hsla(tint, 0.96, 0.72, 0.52 * density * strength)
                } else {
                    hsla(0.116, 0.95, 0.96, 0.85 * density * strength)
                },
            );
        }
    }
    if w >= 220. {
        veils(bounds, angle, strength, dark, window);
    }
    if moon {
        let rise = ((h + radius - moon_y) / (2. * radius)).clamp(0., 1.);
        let pulse = rise * (0.94 + 0.06 * (angle * 4.).sin());
        for (scale, blur, light) in [(3.1, 2.4, 0.82), (1.54, 0.9, 0.92)] {
            halo(
                window,
                rect(
                    moon_x - radius * 0.24,
                    moon_y + radius * 0.2,
                    radius * scale,
                    radius * scale,
                ),
                radius * blur,
                if dark {
                    hsla(0.63, 0.95, light, 0.84 * pulse)
                } else {
                    hsla(0.114, 0.97, 0.98, 0.98 * pulse)
                },
            );
        }
    }
    // A broad scattering of cool stars and a narrow stream of golden sparks.
    let spacing = if dark { 3.5 } else { 6.5 };
    let slots = (w / spacing).min(420.) as u32;
    for slot in 0..slots {
        let seed = 41 + slot * 7;
        let spark = slot % 3 == 0;
        let wave =
            (angle * (2. + (slot % 4) as f32) + sample(seed + 3) * std::f32::consts::TAU).sin();
        let x = (slot as f32 + sample(seed)) * w / slots as f32;
        let t = x / w;
        let y = if spark {
            h * (ribbon(t, angle) + (sample(seed + 1) + sample(seed + 2) - 1.) * 0.24) + wave * 1.6
        } else {
            h * sample(seed + 1)
        };
        if y < 1. || y > h - 1. || (moon && (x - moon_x).hypot(y - moon_y) < radius + 2.) {
            continue;
        }
        let edge = (x.min(w - x) / 56.).min(1.);
        let glint = sample(seed + 4).powi(3);
        let alpha = if spark {
            0.25 + glint * 0.48 + 0.18 * wave
        } else {
            0.12 + glint * 0.42 + wave * 0.08
        };
        let hue = if spark {
            0.115
        } else {
            0.56 + 0.18 * sample(seed + 5)
        };
        let opacity = alpha * strength * edge;
        let color = if dark {
            hsla(hue, 0.87, if spark { 0.83 } else { 0.91 }, opacity)
        } else if spark {
            hsla(0.085, 0.85, 0.41, opacity * 0.87)
        } else if glint > 0.42 {
            hsla(0.12, 0.92, 1., opacity * 1.7)
        } else {
            hsla(0.675, 0.55, 0.42, opacity * 0.82)
        };
        let side = if dark {
            0.78 + glint * 0.82
        } else {
            0.9 + glint * 1.25
        };
        if spark && glint > 0.63 {
            halo(window, rect(x, y, 3., 3.), 3.8, color.opacity(0.83));
        }
        window.paint_quad(fill(rect(x, y, side, side), color).corner_radii(px(side / 2.)));
    }
    if moon {
        crescent(
            bounds.origin + point(px(moon_x), px(moon_y)),
            radius,
            dark,
            window,
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn crescent_rises_on_the_left_sets_on_the_right_and_resets_out_of_view() {
        let mut prev = super::moon_position(0.);
        assert!(prev.0 < 0.05 && prev.1 > 1.255);
        assert!(super::moon_position(4.).1 < 1.255);
        for second in 1..=210 {
            let (x, y) = super::moon_position(second as f32);
            assert!(x > prev.0 && x - prev.0 < 0.008);
            assert!(if second <= 105 {
                y < prev.1
            } else {
                y > prev.1
            });
            prev = (x, y);
        }
        assert!(prev.0 > 0.95);
        for second in 210..=240 {
            assert!(super::moon_position(second as f32).1 > 1.255);
        }
        assert_eq!(super::moon_position(244.), super::moon_position(4.));
    }

    #[test]
    fn stardust_stays_inside_the_header_and_loops_smoothly() {
        for i in 0..=100 {
            let x = i as f32 / 100.;
            assert!(
                (super::ribbon(x, 0.) - super::ribbon(x, std::f32::consts::TAU)).abs() < 0.0001
            );
            for j in 0..36 {
                let y = super::ribbon(x, j as f32 * std::f32::consts::TAU / 36.);
                assert!((0.3..0.85).contains(&y));
            }
        }
    }
}
