//! Edge paths, loops and label placement.

use super::*;

/// Moves each label set between two layers onto its curve, where the curve crosses the
/// label's middle, unless it would land on another label or a node there.
pub(super) fn follow_curves(laid: &mut Layout, label_on: &[Option<usize>], down: bool) {
    for at in 0..laid.edges.len() {
        let edge = &laid.edges[at];
        let Some(rect) = edge.label else { continue };
        if label_on[edge.edge].is_some() {
            continue;
        }
        let middle = rect.center();
        let (along, across) = if down {
            (middle.y, middle.x)
        } else {
            (middle.x, middle.y)
        };
        let Some(on) = cross_at(&edge.segs, along, down) else {
            continue;
        };
        let moved = if down {
            rect.moved(on - across, 0.)
        } else {
            rect.moved(0., on - across)
        };
        let blocked = laid
            .edges
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != at)
            .filter_map(|(_, other)| other.label)
            .chain(laid.nodes.iter().map(|node| node.rect))
            .any(|other| other.overlaps(&moved));
        if blocked {
            continue;
        }
        let (dx, dy) = (moved.x - rect.x, moved.y - rect.y);
        let id = laid.edges[at].edge;
        laid.edges[at].label = Some(moved);
        for text in &mut laid.texts {
            if text.owner == Owner::Edge(id) {
                text.x += dx;
                text.y += dy;
            }
        }
    }
}

/// Where along the layers a line of curves is when it is `along` down the main axis.
fn cross_at(segs: &[Seg], along: f32, down: bool) -> Option<f32> {
    let main = |p: Point| if down { p.y } else { p.x };
    let side = |p: Point| if down { p.x } else { p.y };
    for seg in segs {
        let (a, b) = (main(seg.start()), main(seg.end()));
        if along < a.min(b) || along > a.max(b) || (a - b).abs() < 0.01 {
            continue;
        }
        // The curves here only go one way along the main axis: halve until close.
        let (mut low, mut high) = (0f32, 1f32);
        for _ in 0..24 {
            let t = (low + high) / 2.;
            let here = main(seg.at(t));
            if (here < along) == (a < b) {
                low = t;
            } else {
                high = t;
            }
        }
        return Some(side(seg.at((low + high) / 2.)));
    }
    None
}

/// How far along the main axis the tallest label of a node's loops reaches.
pub(super) fn loop_row(
    loops: &[usize],
    labels: &[Option<(Vec<String>, f32, f32)>],
    axes: &dyn Fn(f32, f32) -> (f32, f32),
) -> f32 {
    loops
        .iter()
        .filter_map(|&edge| labels[edge].as_ref())
        .map(|(_, w, h)| axes(*w, *h).0)
        .fold(0., f32::max)
}

/// A loop from a node back to itself, out of the side after it along its layer, and the
/// box of its label beyond the loop.
#[allow(clippy::too_many_arguments)]
pub(super) fn self_loop(
    extents: &Extents,
    node: usize,
    cross: f32,
    center: f32,
    (index, count): (usize, usize),
    (slot, slots, row): (usize, usize, f32),
    label: Option<(f32, f32)>,
    page: &dyn Fn(f32, f32) -> Point,
    page_rect: &dyn Fn(f32, f32, f32, f32) -> Rect,
) -> (Vec<Seg>, Head, Option<Rect>) {
    let side = cross + extents.before[node];
    let reach = LOOP + 10. * index as f32;
    let rise = 16. + 4. * index as f32;
    let start = page(side, center - 7.);
    let end = page(side, center + 7.);
    let c1 = page(side + reach, center - rise);
    let c2 = page(side + reach, center + rise);
    let (segs, head) = finish_curve(vec![Seg::Cubic(start, c1, c2, end)], false, true);
    let rect = label.map(|(along, across)| {
        let offset = (slot as f32 - (slots as f32 - 1.) / 2.) * (row + 2.);
        let beyond = side + LOOP + 10. * (count - 1) as f32 + 6.;
        page_rect(beyond, center - along / 2. + offset, across, along)
    });
    (
        segs,
        head.unwrap_or(Head {
            tip: end,
            back: end,
        }),
        rect,
    )
}

/// An edge of straight runs: turned round if it was laid out backwards, cut short for
/// its arrowhead, its corners rounded.
pub(super) fn finish_lines(
    mut points: Vec<Point>,
    reversed: bool,
    arrow: bool,
) -> (Vec<Seg>, Option<Head>) {
    if reversed {
        points.reverse();
    }
    // Points in a straight line with their neighbours are not corners.
    let mut kept: Vec<Point> = Vec::new();
    for point in points {
        if kept.last().is_some_and(|last: &Point| {
            (last.x - point.x).abs() < 0.01 && (last.y - point.y).abs() < 0.01
        }) {
            continue;
        }
        if kept.len() >= 2 {
            let (a, b) = (kept[kept.len() - 2], kept[kept.len() - 1]);
            let straight = ((a.x - b.x).abs() < 0.01 && (b.x - point.x).abs() < 0.01)
                || ((a.y - b.y).abs() < 0.01 && (b.y - point.y).abs() < 0.01);
            if straight {
                kept.pop();
            }
        }
        kept.push(point);
    }
    let head = if arrow && kept.len() >= 2 {
        let tip = kept[kept.len() - 1];
        let before = kept[kept.len() - 2];
        let back = toward(tip, before, super::HEAD_LENGTH);
        if let Some(last) = kept.last_mut() {
            *last = back;
        }
        Some(Head { tip, back })
    } else {
        None
    };
    (rounded(&kept, ROUND), head)
}

/// An edge of curves: turned round if it was laid out backwards, its last curve cut short
/// for its arrowhead.
pub(super) fn finish_curve(
    mut segs: Vec<Seg>,
    reversed: bool,
    arrow: bool,
) -> (Vec<Seg>, Option<Head>) {
    if reversed {
        segs.reverse();
        for seg in &mut segs {
            *seg = match *seg {
                Seg::Line(a, b) => Seg::Line(b, a),
                Seg::Cubic(a, b, c, d) => Seg::Cubic(d, c, b, a),
            };
        }
    }
    if !arrow {
        return (segs, None);
    }
    let Some(last) = segs.last_mut() else {
        return (segs, None);
    };
    let (tip, back) = match *last {
        Seg::Line(a, b) => {
            let back = toward(b, a, HEAD_LENGTH);
            *last = Seg::Line(a, back);
            (b, back)
        }
        Seg::Cubic(a, b, c, d) => {
            let from = if (c.x - d.x).abs() + (c.y - d.y).abs() > 0.5 {
                c
            } else {
                b
            };
            let back = toward(d, from, HEAD_LENGTH);
            *last = Seg::Cubic(a, b, c, back);
            (d, back)
        }
    };
    (segs, Some(Head { tip, back }))
}

/// The point `length` from `from` toward `to`.
fn toward(from: Point, to: Point, length: f32) -> Point {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let distance = (dx * dx + dy * dy).sqrt();
    if distance < 0.001 {
        return from;
    }
    let t = (length / distance).min(1.);
    Point::new(from.x + dx * t, from.y + dy * t)
}

/// A group's name at the top left of its box, or the top right when an edge runs
/// through the left.
pub(super) fn group_name(
    name: &str,
    width: f32,
    group: usize,
    rect: Rect,
    edges: &[EdgePath],
) -> Text {
    let line = TextStyle::Group.line_height();
    let top = rect.y + 8.;
    let crosses = |left: f32| {
        let area = Rect::new(left - 3., top, width + 6., line);
        edges.iter().any(|edge| {
            super::super::polyline(&edge.segs)
                .windows(2)
                .any(|pair| crosses_rect(pair[0], pair[1], &area))
        })
    };
    let left = rect.x + 12.;
    let right = rect.right() - 12. - width;
    let (x, anchor) = if crosses(left) && !crosses(right) {
        (rect.right() - 12., Anchor::End)
    } else {
        (left, Anchor::Start)
    };
    Text {
        text: name.to_owned(),
        x,
        y: top,
        width,
        anchor,
        style: TextStyle::Group,
        owner: Owner::Group(group),
    }
}

/// Whether a straight step from `a` to `b` passes through `rect`.
fn crosses_rect(a: Point, b: Point, rect: &Rect) -> bool {
    const STEPS: usize = 8;
    (0..=STEPS).any(|step| {
        let t = step as f32 / STEPS as f32;
        rect.contains(Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t))
    })
}
