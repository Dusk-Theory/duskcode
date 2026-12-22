//! Node spacing and group separation along the cross axis.

use super::*;

/// The sizes of the graph's parts along its two axes.
pub(super) struct Extents {
    /// How far each item reaches along the main axis.
    pub(super) main: Vec<f32>,
    /// How far each item reaches before and after its centre along its layer; after
    /// includes a loop to itself and the loop's label.
    pub(super) before: Vec<f32>,
    pub(super) after: Vec<f32>,
    /// Padding of a group's box: before and after along its layer, before and after
    /// along the main axis.
    pub(super) group_cross: (f32, f32),
    pub(super) group_main: (f32, f32),
}

impl Extents {
    pub(super) fn sep(&self, items: &[Item], a: usize, b: usize) -> f32 {
        let gap = match (items[a].node, items[b].node) {
            (Some(_), Some(_)) => NODE_GAP,
            (None, None) => WAY_GAP,
            _ => (NODE_GAP + WAY_GAP) / 2.,
        };
        let (ga, gb) = (items[a].group, items[b].group);
        let pads = if ga == gb {
            0.
        } else {
            ga.map_or(0., |_| self.group_cross.1) + gb.map_or(0., |_| self.group_cross.0)
        };
        self.after[a] + self.before[b] + gap + pads
    }
}

/// `desired` places of a layer's items moved as little as they can, by weight, while
/// each stays `seps` from the one before: pooling neighbours that would overlap.
fn settle(desired: &[f32], seps: &[f32], weights: &[f32]) -> Vec<f32> {
    let count = desired.len();
    let mut offset = vec![0f32; count];
    for at in 1..count {
        offset[at] = offset[at - 1] + seps[at - 1];
    }
    // Blocks of (mean, weight, length) of the shifted places, kept non-decreasing.
    let mut blocks: Vec<(f32, f32, usize)> = Vec::new();
    for at in 0..count {
        let mut block = (desired[at] - offset[at], weights[at], 1);
        while let Some(&last) = blocks.last() {
            if last.0 <= block.0 {
                break;
            }
            blocks.pop();
            let weight = last.1 + block.1;
            block = (
                (last.0 * last.1 + block.0 * block.1) / weight,
                weight,
                last.2 + block.2,
            );
        }
        blocks.push(block);
    }
    let mut out = Vec::with_capacity(count);
    for (mean, _, length) in blocks {
        for _ in 0..length {
            out.push(mean + offset[out.len()]);
        }
    }
    out
}

/// Each item's place along its layer.
pub(super) fn cross_places(structure: &Structure, extents: &Extents) -> Vec<f32> {
    let items = &structure.items;
    let mut cross = vec![0f32; items.len()];
    let weight = |item: usize| if items[item].node.is_some() { 1. } else { 2. };
    let settle_rank = |rank: &[usize], desired: &[f32]| {
        let seps: Vec<f32> = rank
            .windows(2)
            .map(|pair| extents.sep(items, pair[0], pair[1]))
            .collect();
        let weights: Vec<f32> = rank.iter().map(|&item| weight(item)).collect();
        settle(desired, &seps, &weights)
    };
    for rank in &structure.ranks {
        let placed = settle_rank(rank, &vec![0.; rank.len()]);
        for (&item, x) in rank.iter().zip(placed) {
            cross[item] = x;
        }
    }
    let mean_of = |near: &[usize], cross: &[f32], own: f32| {
        if near.is_empty() {
            own
        } else {
            near.iter().map(|&n| cross[n]).sum::<f32>() / near.len() as f32
        }
    };
    let layers = structure.ranks.len();
    for round in 0..=ROUNDS {
        let downward: Vec<usize> = (1..layers).collect();
        let upward: Vec<usize> = (0..layers.saturating_sub(1)).rev().collect();
        let passes: Vec<(&Vec<usize>, &Vec<Vec<usize>>)> = if round == ROUNDS {
            vec![(&downward, &structure.up)]
        } else {
            vec![(&downward, &structure.up), (&upward, &structure.down)]
        };
        for (order, near) in passes {
            for &rank in order {
                let members = &structure.ranks[rank];
                let desired: Vec<f32> = members
                    .iter()
                    .map(|&item| mean_of(&near[item], &cross, cross[item]))
                    .collect();
                for (&item, x) in members.iter().zip(settle_rank(members, &desired)) {
                    cross[item] = x;
                }
            }
        }
    }
    cross
}

/// Moves items and groups right, never left, until no item stands in a group that is not
/// its own and no two groups on the same layers overlap; gives each group's span along
/// the layers, padding included. It is a longest path over "this is at least that far
/// right of that": each layer's order, each group around its items, every other item
/// of the group's layers on the side the order puts it.
pub(super) fn clear_groups(
    structure: &Structure,
    extents: &Extents,
    cross: &mut [f32],
    least: &[f32],
) -> Vec<(f32, f32)> {
    let items = &structure.items;
    let count = items.len();
    let groups = least.len();
    // Variables: the items, then each group's start and end.
    let start = |g: usize| count + 2 * g;
    let end = |g: usize| count + 2 * g + 1;
    let mut value: Vec<f32> = cross.to_vec();
    value.resize(count + 2 * groups, f32::MIN);
    let mut rules: Vec<(usize, usize, f32)> = Vec::new();
    for rank in &structure.ranks {
        for pair in rank.windows(2) {
            rules.push((pair[0], pair[1], extents.sep(items, pair[0], pair[1])));
        }
    }
    let span: Vec<Option<(usize, usize)>> = (0..groups).map(|g| group_ranks(items, g)).collect();
    let (pad_before, pad_after) = extents.group_cross;
    for g in 0..groups {
        rules.push((start(g), end(g), least[g]));
        for (at, item) in items.iter().enumerate() {
            if item.group == Some(g) {
                rules.push((start(g), at, extents.before[at] + pad_before));
                rules.push((at, end(g), extents.after[at] + pad_after));
                // The group starts where its leftmost item asks, and only moves right.
                let left = cross[at] - extents.before[at] - pad_before;
                value[start(g)] = if value[start(g)] == f32::MIN {
                    left
                } else {
                    value[start(g)].min(left)
                };
            }
        }
        value[end(g)] = value[start(g)];
    }
    let middle: Vec<f32> = (0..groups)
        .map(|g| {
            let members: Vec<f32> = (0..count)
                .filter(|&at| items[at].group == Some(g))
                .map(|at| cross[at])
                .collect();
            members.iter().sum::<f32>() / members.len().max(1) as f32
        })
        .collect();
    let mut in_order: Vec<usize> = (0..groups).collect();
    in_order.sort_by_key(|&g| structure.group_rank[g]);
    for (at, &g) in in_order.iter().enumerate() {
        for &h in &in_order[at + 1..] {
            let overlap = match (span[g], span[h]) {
                (Some((a, b)), Some((c, d))) => a <= d && c <= b,
                _ => false,
            };
            if overlap {
                rules.push((end(g), start(h), NODE_GAP));
            }
        }
    }
    for (rank_at, rank) in structure.ranks.iter().enumerate() {
        // Where each group stands in this layer, as the items before and after it: its
        // own items, or a place between two items that keeps the groups in their order.
        let mut floor = 0;
        for (at, &g) in in_order.iter().enumerate() {
            let Some((first, last)) = span[g] else {
                continue;
            };
            if rank_at < first || rank_at > last {
                continue;
            }
            let own: Vec<usize> = (0..rank.len())
                .filter(|&i| items[rank[i]].group == Some(g))
                .collect();
            let (slot_start, slot_end) = match (own.first(), own.last()) {
                (Some(&a), Some(&b)) => (a, b + 1),
                _ => {
                    let ceiling = (0..rank.len())
                        .find(|&i| {
                            items[rank[i]]
                                .group
                                .is_some_and(|h| in_order[at + 1..].contains(&h))
                        })
                        .unwrap_or(rank.len());
                    let by_middle = (0..rank.len())
                        .filter(|&i| cross[rank[i]] < middle[g])
                        .count();
                    let k = by_middle.clamp(floor, ceiling.max(floor));
                    (k, k)
                }
            };
            floor = floor.max(slot_end);
            for (i, &item) in rank.iter().enumerate() {
                if items[item].group == Some(g) {
                    continue;
                }
                let gap = if items[item].node.is_some() {
                    NODE_GAP
                } else {
                    WAY_GAP
                };
                let own = items[item].group.is_some();
                if i < slot_start {
                    let pad = if own { pad_after } else { 0. };
                    rules.push((item, start(g), extents.after[item] + pad + gap));
                } else if i >= slot_end {
                    let pad = if own { pad_before } else { 0. };
                    rules.push((end(g), item, extents.before[item] + pad + gap));
                }
            }
        }
    }
    // Rounds of pushing; the rules are in order without a circle, so as many rounds as
    // there are variables settle them. A circle would only stop at the cap.
    for _ in 0..=value.len() {
        let mut moved = false;
        for &(from, to, gap) in &rules {
            if value[to] < value[from] + gap - 0.001 {
                value[to] = value[from] + gap;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    cross.copy_from_slice(&value[..count]);
    (0..groups)
        .map(|g| (value[start(g)], value[end(g)]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::settle;

    #[test]
    fn settling_keeps_order_and_spacing_and_moves_little() {
        let placed = settle(&[0., 0., 100.], &[10., 10.], &[1., 1., 1.]);
        assert_eq!(placed, vec![-5., 5., 100.]);
        let placed = settle(&[50., 0.], &[20.], &[1., 1.]);
        assert_eq!(placed, vec![15., 35.]);
    }
}
