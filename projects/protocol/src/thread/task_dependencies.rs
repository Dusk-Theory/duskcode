use super::TaskDuty;
use std::collections::HashMap;

/// `depths` for the core, which holds tasks of its own: each node is its id, its
/// `depends_on` and its duty. The one rule of waves, so the team's barrier and every
/// client draw the same waves.
pub fn depths_of(nodes: &[(&str, &[String], TaskDuty)]) -> Vec<usize> {
    let index: HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(at, (id, _, _))| (*id, at))
        .collect();
    let needs: Vec<Vec<usize>> = nodes
        .iter()
        .enumerate()
        .map(|(at, (_, depends_on, _))| {
            depends_on
                .iter()
                .filter_map(|id| index.get(id.as_str()).copied())
                .filter(|&need| need != at)
                .collect()
        })
        .collect();
    let mut depth: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut on_path = vec![false; nodes.len()];
    for start in 0..nodes.len() {
        if depth[start].is_some() {
            continue;
        }
        // Depth first without recursion: a long chain cannot run out of stack.
        let mut path = vec![(start, 0)];
        on_path[start] = true;
        while let Some((at, next)) = path.last_mut() {
            let at = *at;
            if let Some(&need) = needs[at].get(*next) {
                *next += 1;
                if depth[need].is_none() && !on_path[need] {
                    on_path[need] = true;
                    path.push((need, 0));
                }
            } else {
                let deepest = needs[at].iter().filter_map(|&need| depth[need]).max();
                depth[at] = Some(deepest.map_or(0, |deepest| deepest + 1));
                on_path[at] = false;
                path.pop();
            }
        }
    }
    let mut depths: Vec<usize> = depth.into_iter().map(Option::unwrap_or_default).collect();
    let is_critic = |at: usize| nodes[at].2 == TaskDuty::Critic;
    let last = (0..nodes.len())
        .filter(|&at| !is_critic(at))
        .map(|at| depths[at] + 1)
        .max()
        .unwrap_or(0);
    for (at, depth) in depths.iter_mut().enumerate() {
        if is_critic(at) {
            *depth = last;
        }
    }
    depths
}
