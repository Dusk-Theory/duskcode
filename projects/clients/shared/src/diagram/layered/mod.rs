//! Flow, architecture, tree and state, in layers. Edges that go back are turned round
//! so the graph has no circle (`structure`); each node goes in the layer after the
//! longest path to it, and an edge that skips layers gets a waypoint in each it skips;
//! the order in a layer is settled by sweeps of averages, keeping a group's nodes side by
//! side, and the order with fewest crossings is kept. Nodes then slide toward the middle
//! of their neighbours (`place`), groups are pushed clear of what is not theirs, and edges
//! run between layers in tracks of their own, their labels set where no line runs through.
//!
//! The work is done along two axes: `main`, the way the layers follow each other, and
//! `cross`, along a layer. Going down, main is y; going right, main is x.

use dusk_protocol::thread::diagram::order::{Item, Structure, structure};

use super::geometry::{Point, Rect, Seg, rounded};
use super::{
    Anchor, EdgePath, GroupBox, HEAD_LENGTH, Head, Layout, Measure, NodeBox, Owner, Sized, Text,
    TextStyle, edge_label, edge_texts, node_texts, size,
};
use dusk_protocol::thread::diagram::{Diagram, DiagramKind, Direction};

/// Space between two nodes of a layer, and next to an edge's waypoint.
const NODE_GAP: f32 = 28.;
const WAY_GAP: f32 = 12.;
/// Space inside a group's box around its nodes, and the room its name takes on top.
const GROUP_PAD: f32 = 14.;
const GROUP_HEAD: f32 = 18.;
/// Space between two tracks of edges, and the radius of a corner.
const TRACK: f32 = 8.;
const ROUND: f32 = 6.;
/// How far a loop from a state back to itself stands out.
const LOOP: f32 = 26.;

/// How many rounds slide the nodes toward their neighbours.
const ROUNDS: usize = 8;

mod curves;
mod placement;
use curves::*;
use placement::*;
/// One edge's piece in the space between two layers.
struct Piece {
    edge: usize,
    /// The items it joins, so pieces from one point or into one point can share a track.
    ends: (usize, usize),
    /// Where it leaves the layer before and reaches the one after, along the layers.
    from: f32,
    to: f32,
    track: Option<usize>,
}

/// A label set in the space between two layers: its edge, its span along the layers and
/// its row.
struct Placed {
    edge: usize,
    start: f32,
    end: f32,
    row: usize,
}

pub(super) fn layout(
    diagram: &Diagram,
    measure: &dyn Measure,
    direction: Direction,
    wrap: f32,
) -> Layout {
    let structure = structure(diagram);
    let items = &structure.items;
    let down = direction == Direction::Down;
    let smooth = diagram.kind() == DiagramKind::State;
    let arrows = diagram.kind() != DiagramKind::Tree;
    let edges = diagram.edges();
    let ends = diagram.ends();

    let sized: Vec<Sized> = diagram
        .nodes()
        .iter()
        .map(|node| size(measure, node, wrap))
        .collect();
    // Along the main axis, then along the layer.
    let axes = |w: f32, h: f32| if down { (h, w) } else { (w, h) };
    let labels: Vec<Option<(Vec<String>, f32, f32)>> = edges
        .iter()
        .map(|edge| {
            edge.label
                .as_ref()
                .map(|label| edge_label(measure, label.as_str(), wrap.min(140.)))
        })
        .collect();

    // Loops of a node to itself, in the order given.
    let mut loops: Vec<Vec<usize>> = vec![Vec::new(); sized.len()];
    for (edge, &(from, to)) in ends.iter().enumerate() {
        if from == to {
            loops[from].push(edge);
        }
    }
    let mut extents = Extents {
        main: vec![0.; items.len()],
        before: vec![0.; items.len()],
        after: vec![0.; items.len()],
        group_cross: if down {
            (GROUP_PAD, GROUP_PAD)
        } else {
            (GROUP_PAD + GROUP_HEAD, GROUP_PAD)
        },
        group_main: if down {
            (GROUP_PAD + GROUP_HEAD, GROUP_PAD)
        } else {
            (GROUP_PAD, GROUP_PAD)
        },
    };
    for (at, item) in items.iter().enumerate() {
        if let Some(node) = item.node {
            let (main, across) = axes(sized[node].w, sized[node].h);
            // Labels of loops stack along the node, inside its layer.
            let labelled = loops[node].iter().filter(|&&e| labels[e].is_some()).count();
            let stacked = labelled as f32 * (loop_row(&loops[node], &labels, &axes) + 2.);
            extents.main[at] = main.max(stacked);
            extents.before[at] = across / 2.;
            extents.after[at] = across / 2. + loop_room(&loops[node], &labels, down);
        }
    }
    // An edge that skips layers carries its label on its middle waypoint, which takes
    // the label's room in its layer, so the label sits on the line and nothing else can
    // stand there.
    let mut label_on: Vec<Option<usize>> = vec![None; edges.len()];
    for (edge, chain) in structure.chains.iter().enumerate() {
        if let (Some(chain), Some((_, w, h))) = (chain, &labels[edge])
            && chain.items.len() > 2
        {
            let way = chain.items[chain.items.len() / 2];
            let (main, across) = axes(*w, *h);
            extents.main[way] = main;
            extents.before[way] = across / 2.;
            extents.after[way] = across / 2.;
            label_on[edge] = Some(way);
        }
    }
    let group_names: Vec<String> = diagram
        .groups()
        .iter()
        .map(|group| group.label.as_str().to_uppercase())
        .collect();
    let name_widths: Vec<f32> = group_names
        .iter()
        .map(|name| measure.width(name, TextStyle::Group))
        .collect();
    let least: Vec<f32> = name_widths
        .iter()
        .map(|w| if down { w + 2. * 12. } else { 0. })
        .collect();

    let mut cross = cross_places(&structure, &extents);
    let spans = clear_groups(&structure, &extents, &mut cross, &least);

    // Ports: where an edge leaves or reaches a node along its side, spread so edges do
    // not share one point, in the order of where they go.
    let mut out_port = vec![0f32; edges.len()];
    let mut in_port = vec![0f32; edges.len()];
    for node in 0..sized.len() {
        // A tree's children hang from one point of their parent, as from a bus.
        let spread = diagram.kind() != DiagramKind::Tree
            && !matches!(
                sized[node].figure,
                super::Figure::Diamond | super::Figure::Dot | super::Figure::Ring
            );
        let side = axes(sized[node].w, sized[node].h).1;
        let mut outs: Vec<(f32, usize)> = Vec::new();
        let mut ins: Vec<(f32, usize)> = Vec::new();
        for (edge, chain) in structure.chains.iter().enumerate() {
            let Some(chain) = chain else { continue };
            let length = chain.items.len();
            if chain.items[0] == node {
                outs.push((cross[chain.items[1]], edge));
            }
            if chain.items[length - 1] == node {
                ins.push((cross[chain.items[length - 2]], edge));
            }
        }
        for (list, ports) in [(&mut outs, &mut out_port), (&mut ins, &mut in_port)] {
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let count = list.len();
            let step = if spread && count > 1 {
                ((side - 24.) / (count - 1) as f32).clamp(0., 14.)
            } else {
                0.
            };
            for (at, &(_, edge)) in list.iter().enumerate() {
                ports[edge] = cross[node] + (at as f32 - (count as f32 - 1.) / 2.) * step;
            }
        }
    }

    // The pieces of edges between each pair of layers, their tracks and their labels.
    let layers = structure.ranks.len();
    let mut pieces: Vec<Vec<Piece>> = (0..layers.saturating_sub(1)).map(|_| Vec::new()).collect();
    for (edge, chain) in structure.chains.iter().enumerate() {
        let Some(chain) = chain else { continue };
        let last = chain.items.len() - 1;
        for step in 0..last {
            let (a, b) = (chain.items[step], chain.items[step + 1]);
            pieces[items[a].rank].push(Piece {
                edge,
                ends: (a, b),
                from: if step == 0 { out_port[edge] } else { cross[a] },
                to: if step + 1 == last {
                    in_port[edge]
                } else {
                    cross[b]
                },
                track: None,
            });
        }
    }
    let mut tracks = vec![0usize; pieces.len()];
    if !smooth {
        for (gap, list) in pieces.iter_mut().enumerate() {
            let mut bent: Vec<usize> = (0..list.len())
                .filter(|&at| (list[at].from - list[at].to).abs() > 0.5)
                .collect();
            let span = |p: &Piece| (p.from.min(p.to), p.from.max(p.to));
            bent.sort_by(|&a, &b| {
                let (sa, sb) = (span(&list[a]), span(&list[b]));
                sa.0.total_cmp(&sb.0)
                    .then(sa.1.total_cmp(&sb.1))
                    .then(list[a].edge.cmp(&list[b].edge))
            });
            // Pieces that leave one point, or reach one, may run on top of each other:
            // they read as one line that forks or joins.
            let mut used: Vec<Vec<usize>> = Vec::new();
            for at in bent {
                let (a, b) = span(&list[at]);
                let shares = |other: &Piece| {
                    let mine = &list[at];
                    (other.ends.0 == mine.ends.0 && (other.from - mine.from).abs() < 0.5)
                        || (other.ends.1 == mine.ends.1 && (other.to - mine.to).abs() < 0.5)
                };
                let free = used.iter().position(|track| {
                    track.iter().all(|&other| {
                        let (c, d) = span(&list[other]);
                        !(a < d - 0.5 && c < b - 0.5) || shares(&list[other])
                    })
                });
                let track = free.unwrap_or_else(|| {
                    used.push(Vec::new());
                    used.len() - 1
                });
                used[track].push(at);
                list[at].track = Some(track);
            }
            tracks[gap] = used.len();
        }
    }
    let mut placed: Vec<Vec<Placed>> = (0..pieces.len()).map(|_| Vec::new()).collect();
    let mut rows: Vec<Vec<f32>> = (0..pieces.len()).map(|_| Vec::new()).collect();
    for (edge, chain) in structure.chains.iter().enumerate() {
        let (Some(chain), Some((_, w, h))) = (chain, &labels[edge]) else {
            continue;
        };
        if label_on[edge].is_some() {
            continue;
        }
        let gap = items[chain.items[chain.items.len() - 2]].rank;
        let (main, across) = axes(*w, *h);
        let at = in_port[edge];
        let lines: Vec<f32> = pieces[gap]
            .iter()
            .filter(|p| p.edge != edge)
            .map(|p| p.to)
            .collect();
        let candidates = [
            (at - across / 2., at + across / 2.),
            (at + 5., at + 5. + across),
            (at - 5. - across, at - 5.),
        ];
        let clear_of_lines = |(a, b): (f32, f32)| lines.iter().all(|&x| x <= a - 3. || x >= b + 3.);
        let mut choice = None;
        'rows: for row in 0..=rows[gap].len() {
            for &(a, b) in &candidates {
                let clear_of_labels = placed[gap]
                    .iter()
                    .filter(|p| p.row == row)
                    .all(|p| b + 6. <= p.start || a >= p.end + 6.);
                if clear_of_lines((a, b)) && clear_of_labels {
                    choice = Some((row, a, b));
                    break 'rows;
                }
            }
        }
        let (row, a, b) = choice.unwrap_or((rows[gap].len(), candidates[0].0, candidates[0].1));
        if row == rows[gap].len() {
            rows[gap].push(0.);
        }
        rows[gap][row] = rows[gap][row].max(main);
        placed[gap].push(Placed {
            edge,
            start: a,
            end: b,
            row,
        });
    }

    // Along the main axis: each layer's band, and the space after it.
    let mut band = vec![(0f32, 0f32); layers];
    let mut gap_layout: Vec<GapLayout> = Vec::new();
    let mut main = 0.;
    let groups_ending = |rank: usize| {
        (0..diagram.groups().len())
            .any(|g| group_ranks(items, g).is_some_and(|(_, last)| last == rank))
    };
    let groups_starting = |rank: usize| {
        (0..diagram.groups().len())
            .any(|g| group_ranks(items, g).is_some_and(|(first, _)| first == rank))
    };
    for rank in 0..layers {
        let size = structure.ranks[rank]
            .iter()
            .map(|&item| extents.main[item])
            .fold(0., f32::max);
        band[rank] = (main, size);
        main += size;
        if rank + 1 < layers {
            let end_pad = if groups_ending(rank) {
                extents.group_main.1
            } else {
                0.
            };
            let start_pad = if groups_starting(rank + 1) {
                extents.group_main.0
            } else {
                0.
            };
            let track_room = if tracks[rank] > 0 {
                tracks[rank] as f32 * TRACK + 4.
            } else {
                0.
            };
            let label_room: f32 = rows[rank].iter().map(|size| size + 4.).sum();
            let least = if smooth && label_room > 0. { 96. } else { 40. };
            let inner = (12. + track_room + label_room + HEAD_LENGTH + 7.).max(least);
            // Curves meet at their ends, so their labels stand in the middle of the space,
            // where the curves are apart; straight runs set theirs after the tracks.
            let labels = if smooth {
                main + end_pad + (inner - label_room) / 2.
            } else {
                main + end_pad + 12. + track_room
            };
            let layout = GapLayout {
                tracks: main + end_pad + 12.,
                labels,
            };
            gap_layout.push(layout);
            main += end_pad + inner + start_pad;
        }
    }
    let center = |item: usize| band[items[item].rank].0 + band[items[item].rank].1 / 2.;
    let near_side = |item: usize| center(item) - extents.main[item] / 2.;
    let far_side = |item: usize| center(item) + extents.main[item] / 2.;

    // From the two axes to the page.
    let page = |cross: f32, main: f32| {
        if down {
            Point::new(cross, main)
        } else {
            Point::new(main, cross)
        }
    };
    let page_rect = |cross: f32, main: f32, across: f32, along: f32| {
        if down {
            Rect::new(cross, main, across, along)
        } else {
            Rect::new(main, cross, along, across)
        }
    };

    let mut laid = Layout::empty();
    let mut node_rects = vec![Rect::default(); sized.len()];
    for (node, sized) in sized.iter().enumerate() {
        let (along, across) = axes(sized.w, sized.h);
        let rect = page_rect(
            cross[node] - across / 2.,
            center(node) - along / 2.,
            across,
            along,
        );
        node_rects[node] = rect;
        laid.nodes.push(NodeBox {
            node,
            rect,
            figure: sized.figure,
            tone: diagram.nodes()[node].tone,
        });
        node_texts(measure, node, sized, rect, &mut laid.texts);
    }

    for (edge, chain) in structure.chains.iter().enumerate() {
        let (from, to) = ends[edge];
        let style = edges[edge].style();
        let Some(chain) = chain else {
            let index = loops[from].iter().position(|&e| e == edge).unwrap_or(0);
            let labelled: Vec<usize> = loops[from]
                .iter()
                .copied()
                .filter(|&e| labels[e].is_some())
                .collect();
            let slot = (
                labelled.iter().position(|&e| e == edge).unwrap_or(0),
                labelled.len(),
                loop_row(&loops[from], &labels, &axes),
            );
            let (segs, head, label) = self_loop(
                &extents,
                from,
                cross[from],
                center(from),
                (index, loops[from].len()),
                slot,
                labels[edge].as_ref().map(|(_, w, h)| axes(*w, *h)),
                &page,
                &page_rect,
            );
            if let (Some(rect), Some((lines, _, _))) = (label, &labels[edge]) {
                laid.texts.extend(edge_texts(measure, edge, lines, rect));
            }
            laid.edges.push(EdgePath {
                edge,
                from,
                to,
                segs,
                head: Some(head),
                style,
                label,
            });
            continue;
        };
        let last = chain.items.len() - 1;
        let start = (out_port[edge], far_side(chain.items[0]));
        let mut segs: Vec<Seg> = Vec::new();
        let mut points = vec![page(start.0, start.1)];
        let mut current = start;
        for step in 0..last {
            let gap = items[chain.items[step]].rank;
            let next = chain.items[step + 1];
            let piece = pieces[gap].iter().find(|p| p.edge == edge);
            let target_cross = piece.map_or(cross[next], |p| p.to);
            let arrive = if step + 1 == last {
                near_side(next)
            } else {
                band[items[next].rank].0
            };
            if smooth {
                let middle = (current.1 + arrive) / 2.;
                segs.push(Seg::Cubic(
                    page(current.0, current.1),
                    page(current.0, middle),
                    page(target_cross, middle),
                    page(target_cross, arrive),
                ));
            } else if let Some(track) = piece.and_then(|p| p.track) {
                let level = gap_layout[gap].tracks + track as f32 * TRACK;
                points.push(page(current.0, level));
                points.push(page(target_cross, level));
            }
            if step + 1 == last {
                points.push(page(target_cross, arrive));
            } else {
                let (top, size) = band[items[next].rank];
                points.push(page(target_cross, top));
                points.push(page(target_cross, top + size));
                if smooth {
                    segs.push(Seg::Line(
                        page(target_cross, top),
                        page(target_cross, top + size),
                    ));
                }
            }
            current = (
                target_cross,
                band[items[next].rank].0 + band[items[next].rank].1,
            );
        }
        let (segs, head) = if smooth {
            finish_curve(segs, chain.reversed, arrows)
        } else {
            finish_lines(points, chain.reversed, arrows)
        };
        let on_way = label_on[edge].map(|way| {
            let (along, across) = (extents.main[way], extents.before[way] * 2.);
            page_rect(
                cross[way] - across / 2.,
                center(way) - along / 2.,
                across,
                along,
            )
        });
        let label = on_way.or_else(|| {
            placed
                .iter()
                .enumerate()
                .flat_map(|(gap, list)| list.iter().map(move |p| (gap, p)))
                .find(|(_, p)| p.edge == edge)
                .map(|(gap, p)| {
                    let row_start: f32 = gap_layout[gap].labels
                        + rows[gap][..p.row].iter().map(|size| size + 4.).sum::<f32>();
                    let along = rows[gap][p.row];
                    let own = labels[edge].as_ref().map_or(0., |(_, w, h)| axes(*w, *h).0);
                    page_rect(
                        p.start,
                        row_start + (along - own) / 2.,
                        p.end - p.start,
                        own,
                    )
                })
        });
        if let (Some(rect), Some((lines, _, _))) = (label, &labels[edge]) {
            laid.texts.extend(edge_texts(measure, edge, lines, rect));
        }
        laid.edges.push(EdgePath {
            edge,
            from,
            to,
            segs,
            head,
            style,
            label,
        });
    }
    laid.edges.sort_by_key(|path| path.edge);
    if smooth {
        follow_curves(&mut laid, &label_on, down);
    }

    for (group, name) in group_names.iter().enumerate() {
        let (start, end) = spans[group];
        let Some((first, last)) = group_ranks(items, group) else {
            continue;
        };
        let main_start = band[first].0 - extents.group_main.0;
        let main_end = band[last].0 + band[last].1 + extents.group_main.1;
        let mut rect = page_rect(start, main_start, end - start, main_end - main_start);
        if !down && rect.w < name_widths[group] + 24. {
            let grow = name_widths[group] + 24. - rect.w;
            rect = Rect::new(rect.x - grow / 2., rect.y, rect.w + grow, rect.h);
        }
        laid.groups.push(GroupBox { group, rect });
        laid.texts.push(group_name(
            name,
            name_widths[group],
            group,
            rect,
            &laid.edges,
        ));
    }
    laid.fit()
}

/// Where the spaces between two layers put their parts along the main axis: the first
/// track, and the first row of labels.
struct GapLayout {
    tracks: f32,
    labels: f32,
}

fn group_ranks(items: &[Item], group: usize) -> Option<(usize, usize)> {
    let ranks = items
        .iter()
        .filter(|item| item.group == Some(group))
        .map(|item| item.rank);
    let first = ranks.clone().min()?;
    Some((first, ranks.max()?))
}

/// The room a node's loops to itself take beside it: the loops and their labels.
fn loop_room(loops: &[usize], labels: &[Option<(Vec<String>, f32, f32)>], down: bool) -> f32 {
    if loops.is_empty() {
        return 0.;
    }
    let widest = loops
        .iter()
        .filter_map(|&edge| labels[edge].as_ref())
        .map(|(_, w, h)| if down { *w } else { *h })
        .fold(0., f32::max);
    LOOP + 10. * (loops.len() - 1) as f32 + 8. + widest
}
