//! Draw a single pose in the canvas coordinate system.

use super::*;

fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    Rgba {
        r: lerp(a.r, b.r, k),
        g: lerp(a.g, b.g, k),
        b: lerp(a.b, b.b, k),
        a: lerp(a.a, b.a, k),
    }
}

/// Draws box units into the canvas.
struct Pen<'a> {
    window: &'a mut Window,
    origin: Point<Pixels>,
    scale: f32,
}

impl Pen<'_> {
    fn bounds(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(
                self.origin.x + px(x * self.scale),
                self.origin.y + px(y * self.scale),
            ),
            size: size(px(w.max(0.) * self.scale), px(h.max(0.) * self.scale)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba, opacity: f32) {
        let opacity = clamp01(opacity);
        if opacity <= 0. {
            return;
        }
        let bounds = self.bounds(x, y, w, h);
        let color = Hsla::from(Rgba {
            a: color.a * opacity,
            ..color
        });
        self.window
            .paint_quad(fill(bounds, color).corner_radii(px(r * self.scale)));
    }

    /// A circle, or a pill when w and h differ, around its center.
    fn dot(&mut self, cx: f32, cy: f32, w: f32, h: f32, color: Rgba, opacity: f32) {
        self.rect(
            cx - w / 2.,
            cy - h / 2.,
            w,
            h,
            w.min(h) / 2.,
            color,
            opacity,
        );
    }
}

pub(super) fn paint(p: &Pose, tint: Rgba, bounds: Bounds<Pixels>, window: &mut Window) {
    let bg = rgb(0x111318);
    let ink = rgb(0x14161c);
    let grey = rgb(0x7a7f8a);
    let white = rgb(0xffffff);
    let t0 = mix(tint, grey, p.desat * 0.85);
    let body = mix(t0, bg, p.desat * 0.25);
    let scale = f32::from(bounds.size.width) / 100.;
    let mut pen = Pen {
        window,
        origin: bounds.origin,
        scale,
    };
    let orbit: Vec<(f32, f32, bool)> = (0..3)
        .map(|i| {
            let a = p.orbit_a + i as f32 * TAU / 3.;
            (
                p.cx + 33. * a.cos(),
                p.cy - 6. + 10.5 * a.sin(),
                a.sin() > 0.,
            )
        })
        .collect();
    // The horizon: what is under the line is set, so it is cut off.
    let sky = pen.bounds(0., 0., 100., 74.);
    pen.window
        .with_content_mask(Some(ContentMask { bounds: sky }), |window| {
            let mut pen = Pen {
                window,
                origin: bounds.origin,
                scale,
            };
            for &(x, y, front) in &orbit {
                let o = p.orbit_o * if front { 0. } else { 0.5 };
                pen.dot(x, y, 4., 4., body, o);
            }
            for i in 0..8 {
                let a = p.spin + i as f32 * TAU / 8. - PI / 2.;
                let highlight = 0.12 + 0.88 * (a - p.head).cos().max(0.).powi(4);
                let (x, y) = (p.cx + p.ring_r * a.cos(), p.cy + p.ring_r * a.sin());
                pen.dot(
                    x,
                    y,
                    4.6,
                    4.6,
                    body,
                    p.ring_o * lerp(1., highlight, p.head_mix),
                );
            }
            let (w, h) = (2. * R * p.sx, 2. * R * p.sy);
            let sun = pen.bounds(p.cx - w / 2., p.cy - h / 2., w, h);
            let radius = px(w.min(h) / 2. * scale);
            // gpui's blur radius is a sigma; the prototype's CSS blur is twice that.
            pen.window.paint_drop_shadows(
                sun,
                Corners::all(radius),
                &[BoxShadow {
                    color: Hsla::from(Rgba {
                        a: 0.5 * p.glow,
                        ..t0
                    }),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(9. * p.glow * scale),
                    spread_radius: px(1.5 * p.glow * scale),
                    inset: false,
                }],
            );
            pen.dot(p.cx, p.cy, w, h, body, 1.);
            // Happy and heavy eyes are body-colored covers over plain eyes: a circle from
            // below leaves a crescent, a lid from above leaves a tired slit.
            for side in [-1., 1.] {
                let ex = p.cx + side * 8.5 * p.sx + p.gx;
                let ey = p.cy - 3. * p.sy + p.gy;
                let w = 7. * p.eye_w * p.sx;
                let h = (11. * p.eye_o * p.sy).max(1.8);
                pen.rect(ex - w / 2., ey - h / 2., w, h, w.min(h) / 2., ink, 1.);
                if p.happy > 0.01 {
                    pen.dot(ex, ey + lerp(11., 3.2, p.happy), 11., 11., body, 1.);
                }
                if p.sad > 0.01 {
                    let lid = 6. + h * 0.5 * p.sad;
                    pen.rect(
                        ex - w / 2. - 1.,
                        ey - h / 2. - 6.,
                        w + 2.,
                        lid,
                        1.,
                        body,
                        1.,
                    );
                }
            }
            for &(x, y, front) in &orbit {
                let o = p.orbit_o * if front { 1. } else { 0. };
                pen.dot(x, y, 4., 4., mix(body, white, 0.25), o);
            }
        });
    for (i, o) in p.stars.iter().enumerate() {
        let lift = if i == 1 { 3. } else { 0. };
        let x = p.cx + (i as f32 - 1.) * 10.;
        pen.dot(x, p.cy - R - 9. - lift, 4.4, 4.4, mix(body, white, 0.2), *o);
    }
    // The line and the reflection are see-through tint, so they sit on any background.
    pen.rect(8., 73., 84., 2.4, 1.2, t0, 0.45);
    let light = 0.4 + 0.6 * p.glow;
    pen.dot(p.cx, 80., 26. * p.ref_w, 2.2, t0, p.ref_o * 0.5 * light);
    pen.dot(p.cx, 86., 14. * p.ref_w, 2.2, t0, p.ref_o * 0.3 * light);
}
