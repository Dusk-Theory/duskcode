//! Shared diagram traversal for transcripts and graphical clients.
use super::Diagram;
use std::collections::BTreeSet;
const SWEEPS: usize = 24;
/// The graph in layers, before anything has a size.
pub struct Structure {
    /// Items of each layer in order: a node, or the waypoint of an edge.
    pub ranks: Vec<Vec<usize>>,
    pub items: Vec<Item>,
    /// Each edge as the items it runs through, or `None` for a loop to itself.
    pub chains: Vec<Option<Chain>>,
    pub up: Vec<Vec<usize>>,
    pub down: Vec<Vec<usize>>,
    /// Each group's place in the one order of groups along every layer.
    pub group_rank: Vec<usize>,
}

#[derive(Clone, Copy)]
pub struct Item {
    pub node: Option<usize>,
    pub rank: usize,
    pub group: Option<usize>,
}

pub struct Chain {
    pub items: Vec<usize>,
    /// Drawn the other way round from how it was laid out: it closes a circle.
    pub reversed: bool,
}

/// The nodes in reading order: layer by layer, each in its place along the layer.
pub fn reading_order(diagram: &Diagram) -> Vec<usize> {
    if !diagram.kind().layered() {
        return (0..diagram.nodes().len()).collect();
    }
    let structure = structure(diagram);
    structure
        .ranks
        .iter()
        .flatten()
        .filter_map(|&item| structure.items[item].node)
        .collect()
}

pub fn structure(diagram: &Diagram) -> Structure {
    let count = diagram.nodes().len();
    let ends = diagram.ends();
    let reversed = back_edges(count, &ends);
    // Each edge the way it is laid out: from a layer to a later one.
    let laid: Vec<Option<(usize, usize)>> = ends
        .iter()
        .zip(&reversed)
        .map(|(&(from, to), &back)| match (from == to, back) {
            (true, _) => None,
            (false, false) => Some((from, to)),
            (false, true) => Some((to, from)),
        })
        .collect();
    let rank = ranks(count, &laid);

    let mut items: Vec<Item> = (0..count)
        .map(|node| Item {
            node: Some(node),
            rank: rank[node],
            group: diagram.group_of(node),
        })
        .collect();
    let mut chains = Vec::new();
    for (edge, laid) in laid.iter().enumerate() {
        let Some((from, to)) = *laid else {
            chains.push(None);
            continue;
        };
        let group = match (diagram.group_of(from), diagram.group_of(to)) {
            (Some(a), Some(b)) if a == b => Some(a),
            _ => None,
        };
        let mut chain = vec![from];
        for between in rank[from] + 1..rank[to] {
            chain.push(items.len());
            items.push(Item {
                node: None,
                rank: between,
                group,
            });
        }
        chain.push(to);
        chains.push(Some(Chain {
            items: chain,
            reversed: reversed[edge],
        }));
    }
    let (mut up, mut down) = (vec![Vec::new(); items.len()], vec![Vec::new(); items.len()]);
    for chain in chains.iter().flatten() {
        for pair in chain.items.windows(2) {
            down[pair[0]].push(pair[1]);
            up[pair[1]].push(pair[0]);
        }
    }
    let layers = rank.iter().copied().max().unwrap_or(0) + 1;
    let mut ranks = vec![Vec::new(); layers];
    for (at, item) in items.iter().enumerate() {
        ranks[item.rank].push(at);
    }
    let mut structure = Structure {
        ranks,
        items,
        chains,
        up,
        down,
        group_rank: Vec::new(),
    };
    structure.group_rank = order(&mut structure, diagram.groups().len());
    structure
}

/// The edges that close a circle, found by a walk in depth from the nodes nothing points
/// to, in the order they are given.
fn back_edges(count: usize, ends: &[(usize, usize)]) -> Vec<bool> {
    let mut out = vec![Vec::new(); count];
    let mut pointed = vec![false; count];
    for (edge, &(from, to)) in ends.iter().enumerate() {
        if from != to {
            out[from].push((edge, to));
            pointed[to] = true;
        }
    }
    let mut back = vec![false; ends.len()];
    // 0 not seen, 1 on the walk, 2 done.
    let mut state = vec![0u8; count];
    let starts = (0..count)
        .filter(|&node| !pointed[node])
        .chain(0..count)
        .collect::<Vec<_>>();
    for start in starts {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut walk = vec![(start, 0usize)];
        while let Some(&(node, next)) = walk.last() {
            if let Some(&(edge, to)) = out[node].get(next) {
                if let Some(top) = walk.last_mut() {
                    top.1 += 1;
                }
                match state[to] {
                    0 => {
                        state[to] = 1;
                        walk.push((to, 0));
                    }
                    1 => back[edge] = true,
                    _ => {}
                }
            } else {
                state[node] = 2;
                walk.pop();
            }
        }
    }
    back
}

/// Each node's layer: one after the latest of the nodes before it. A node nothing points
/// to stays in the first layer, so the parts that start things line up there.
fn ranks(count: usize, laid: &[Option<(usize, usize)>]) -> Vec<usize> {
    let mut rank = vec![0usize; count];
    let mut waiting = vec![0usize; count];
    let mut out = vec![Vec::new(); count];
    for &(from, to) in laid.iter().flatten() {
        out[from].push(to);
        waiting[to] += 1;
    }
    let mut ready: BTreeSet<usize> = (0..count).filter(|&n| waiting[n] == 0).collect();
    while let Some(node) = ready.pop_first() {
        for &to in &out[node] {
            rank[to] = rank[to].max(rank[node] + 1);
            waiting[to] -= 1;
            if waiting[to] == 0 {
                ready.insert(to);
            }
        }
    }
    rank
}

/// Orders each layer: sweeps down and up, each item to the average place of its
/// neighbours in the layer before, a group's items kept together and the groups in one
/// order on every layer. The order with fewest crossings wins.
fn order(structure: &mut Structure, groups: usize) -> Vec<usize> {
    let mut place = vec![0usize; structure.items.len()];
    let set_places = |ranks: &[Vec<usize>], place: &mut [usize]| {
        for rank in ranks {
            for (at, &item) in rank.iter().enumerate() {
                place[item] = at;
            }
        }
    };
    set_places(&structure.ranks, &mut place);
    // Groups together from the start, so even the first order keeps them whole, and in
    // one order for good: were it to change, two layers could put two groups each side
    // of the other.
    let first_order = group_order(structure, &place, groups);
    for rank in 0..structure.ranks.len() {
        let keyed = structure.ranks[rank]
            .iter()
            .enumerate()
            .map(|(at, &item)| (at as f32, item))
            .collect();
        structure.ranks[rank] = arrange(keyed, &structure.items, &first_order);
    }
    set_places(&structure.ranks, &mut place);
    let mut best = structure.ranks.clone();
    let mut fewest = crossings(structure, &place);
    let layers = structure.ranks.len();
    for sweep in 0..SWEEPS {
        if fewest == 0 && sweep > 1 {
            break;
        }
        let group_order = &first_order;
        let downward = sweep % 2 == 0;
        let rank_order: Vec<usize> = if downward {
            (1..layers).collect()
        } else {
            (0..layers.saturating_sub(1)).rev().collect()
        };
        for rank in rank_order {
            let items = &structure.items;
            let neighbours = if downward {
                &structure.up
            } else {
                &structure.down
            };
            let keyed: Vec<(f32, usize)> = structure.ranks[rank]
                .iter()
                .enumerate()
                .map(|(at, &item)| {
                    let near = &neighbours[item];
                    let key = if near.is_empty() {
                        at as f32
                    } else {
                        near.iter().map(|&n| place[n] as f32).sum::<f32>() / near.len() as f32
                    };
                    (key, item)
                })
                .collect();
            structure.ranks[rank] = arrange(keyed, items, group_order);
            for (at, &item) in structure.ranks[rank].iter().enumerate() {
                place[item] = at;
            }
        }
        let count = crossings(structure, &place);
        if count < fewest {
            fewest = count;
            best = structure.ranks.clone();
        }
    }
    structure.ranks = best;
    first_order
}

/// The groups by where their nodes stand on average, left to right.
fn group_order(structure: &Structure, place: &[usize], groups: usize) -> Vec<usize> {
    let mut sums = vec![(0f32, 0usize); groups];
    for (at, item) in structure.items.iter().enumerate() {
        if let (Some(group), Some(_)) = (item.group, item.node) {
            let width = structure.ranks[item.rank].len().max(1) as f32;
            sums[group].0 += (place[at] as f32 + 0.5) / width;
            sums[group].1 += 1;
        }
    }
    let mut order: Vec<usize> = (0..groups).collect();
    let mean = |g: usize| sums[g].0 / sums[g].1.max(1) as f32;
    order.sort_by(|&a, &b| mean(a).total_cmp(&mean(b)).then(a.cmp(&b)));
    // The place of each group in that order.
    let mut rank = vec![0; groups];
    for (at, &group) in order.iter().enumerate() {
        rank[group] = at;
    }
    rank
}

/// One layer's items by their keys, a group's items side by side where its average puts
/// them, and the groups in their one order.
fn arrange(mut keyed: Vec<(f32, usize)>, items: &[Item], group_order: &[usize]) -> Vec<usize> {
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    enum Unit {
        Item(usize),
        Group(usize),
    }
    let mut group_keys: Vec<(usize, f32, usize)> = Vec::new();
    for &(key, item) in &keyed {
        if let Some(group) = items[item].group {
            match group_keys.iter_mut().find(|(g, _, _)| *g == group) {
                Some(entry) => {
                    entry.1 += key;
                    entry.2 += 1;
                }
                None => group_keys.push((group, key, 1)),
            }
        }
    }
    let mut units: Vec<(f32, Unit)> = Vec::new();
    for &(key, item) in &keyed {
        match items[item].group {
            None => units.push((key, Unit::Item(item))),
            Some(group) => {
                if !units
                    .iter()
                    .any(|(_, unit)| matches!(unit, Unit::Group(g) if *g == group))
                {
                    let (_, sum, count) = group_keys
                        .iter()
                        .find(|(g, _, _)| *g == group)
                        .copied()
                        .unwrap_or((group, key, 1));
                    units.push((sum / count as f32, Unit::Group(group)));
                }
            }
        }
    }
    units.sort_by(|a, b| a.0.total_cmp(&b.0));
    // The groups take the places groups have, in the one order.
    let mut groups: Vec<usize> = units
        .iter()
        .filter_map(|(_, unit)| match unit {
            Unit::Group(g) => Some(*g),
            Unit::Item(_) => None,
        })
        .collect();
    groups.sort_by_key(|&g| group_order.get(g).copied().unwrap_or(g));
    let mut groups = groups.into_iter();
    let mut out = Vec::with_capacity(keyed.len());
    for (_, unit) in &units {
        match unit {
            Unit::Item(item) => out.push(*item),
            Unit::Group(_) => {
                if let Some(group) = groups.next() {
                    out.extend(
                        keyed
                            .iter()
                            .filter(|(_, item)| items[*item].group == Some(group))
                            .map(|(_, item)| *item),
                    );
                }
            }
        }
    }
    out
}

/// How many pairs of edges cross between neighbouring layers.
fn crossings(structure: &Structure, place: &[usize]) -> usize {
    let mut total = 0;
    for rank in &structure.ranks {
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for &item in rank {
            for &next in &structure.down[item] {
                pairs.push((place[item], place[next]));
            }
        }
        for (at, a) in pairs.iter().enumerate() {
            for b in &pairs[at + 1..] {
                if (a.0 < b.0 && a.1 > b.1) || (a.0 > b.0 && a.1 < b.1) {
                    total += 1;
                }
            }
        }
    }
    total
}
