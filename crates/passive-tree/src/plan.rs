use crate::model::{NodeKind, PassiveTree};
use pob::PobBuild;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanStep {
    pub node_id: u32,
    pub name: String,
    pub kind: NodeKind,
    pub checkpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub class_name: String,
    pub steps: Vec<PlanStep>,
    pub ascendancy_steps: Vec<PlanStep>,
    pub warnings: Vec<String>,
}

/// PoB ids at or above this belong to cluster jewel sub-trees, not in the tree data.
const CLUSTER_ID_MIN: u32 = 65536;
const TREE_VERSION: &str = "3_30";

/// Turns the build's tree specs (e.g. "Lv 30", "Lv 60", "Final") into one
/// point-by-point order. Within a spec it walks to the nearest notable,
/// keystone or jewel socket first, then fills remaining small nodes.
/// It only ever walks through nodes the build itself allocates.
pub fn build_plan(tree: &PassiveTree, build: &PobBuild) -> Plan {
    let mut plan = Plan {
        class_name: build.class_name.clone(),
        steps: vec![],
        ascendancy_steps: vec![],
        warnings: vec![],
    };
    let Some(&start) = tree.class_starts.get(&build.class_name) else {
        plan.warnings.push(format!("Không biết class \"{}\" trong dữ liệu cây {TREE_VERSION}", build.class_name));
        return plan;
    };
    let asc_start = build.ascendancy.as_ref().and_then(|a| {
        tree.nodes
            .values()
            .find(|n| n.kind == NodeKind::AscendancyStart && n.ascendancy.as_ref() == Some(a))
            .map(|n| n.id)
    });

    let mut main = Walker::new(tree, start);
    let mut asc = asc_start.map(|s| Walker::new(tree, s));
    let mut warned_cluster = false;
    let mut warned: HashSet<u32> = HashSet::new();

    for spec in &build.specs {
        if !spec.tree_version.is_empty() && spec.tree_version != TREE_VERSION {
            plan.warnings.push(format!(
                "Bản cây \"{}\" dùng phiên bản {}, app đang dùng {TREE_VERSION}; vài node có thể sai",
                spec.title, spec.tree_version
            ));
        }
        let mut main_targets = Vec::new();
        let mut asc_targets = Vec::new();
        let mut masteries = Vec::new();
        for &id in &spec.nodes {
            if id >= CLUSTER_ID_MIN {
                if !warned_cluster {
                    plan.warnings.push("Node của cluster jewel chưa hỗ trợ, đã bỏ qua".into());
                    warned_cluster = true;
                }
                continue;
            }
            let Some(node) = tree.nodes.get(&id) else {
                if warned.insert(id) {
                    plan.warnings.push(format!("Không tìm thấy node {id} trong dữ liệu cây {TREE_VERSION}"));
                }
                continue;
            };
            match node.kind {
                NodeKind::ClassStart | NodeKind::AscendancyStart => {}
                NodeKind::Mastery => masteries.push(id),
                _ if node.ascendancy.is_some() => asc_targets.push(id),
                _ => main_targets.push(id),
            }
        }
        for id in main.walk(&main_targets) {
            if warned.insert(id) {
                plan.warnings.push(format!("Không nối được tới \"{}\" ({id}) từ các node đã chọn", tree.nodes[&id].name));
            }
        }
        if let Some(w) = asc.as_mut() {
            for id in w.walk(&asc_targets) {
                if warned.insert(id) {
                    plan.warnings.push(format!("Không nối được tới \"{}\" ({id}) trong ascendancy", tree.nodes[&id].name));
                }
            }
        } else if !asc_targets.is_empty() && warned.insert(0) {
            plan.warnings.push("Build có node ascendancy nhưng không rõ ascendancy nào".into());
        }
        plan.steps.extend(main.take_new().into_iter().map(|id| step(tree, id, &spec.title)));
        if let Some(w) = asc.as_mut() {
            plan.ascendancy_steps.extend(w.take_new().into_iter().map(|id| step(tree, id, &spec.title)));
        }
        for m in masteries {
            if plan.steps.iter().any(|s| s.node_id == m) {
                continue;
            }
            insert_mastery(tree, &mut plan.steps, m, spec);
        }
    }
    plan
}

fn step(tree: &PassiveTree, id: u32, checkpoint: &str) -> PlanStep {
    let n = &tree.nodes[&id];
    PlanStep { node_id: id, name: n.name.clone(), kind: n.kind, checkpoint: checkpoint.to_string() }
}

/// POE1 lets you take a mastery once a notable of its cluster is allocated,
/// so it goes right after the first notable of its group (or, failing that,
/// after the first node of its group, or at the end).
fn insert_mastery(tree: &PassiveTree, steps: &mut Vec<PlanStep>, mastery: u32, spec: &pob::TreeSpec) {
    let m = &tree.nodes[&mastery];
    let in_group = |s: &PlanStep| tree.nodes[&s.node_id].group == m.group;
    let pos = steps
        .iter()
        .position(|s| in_group(s) && s.kind == NodeKind::Notable)
        .or_else(|| steps.iter().position(in_group))
        .map(|i| i + 1)
        .unwrap_or(steps.len());
    let effect = spec
        .mastery_effects
        .iter()
        .find(|(node, _)| *node == mastery)
        .and_then(|(_, e)| m.mastery_effects.iter().find(|me| me.id == *e));
    let name = match effect {
        Some(e) => format!("{}: {}", m.name, e.stats.join("; ")),
        None => m.name.clone(),
    };
    steps.insert(pos, PlanStep { node_id: mastery, name, kind: NodeKind::Mastery, checkpoint: spec.title.clone() });
}

struct Walker<'a> {
    tree: &'a PassiveTree,
    allocated: HashSet<u32>,
    new: Vec<u32>,
}

impl<'a> Walker<'a> {
    fn new(tree: &'a PassiveTree, start: u32) -> Self {
        Self { tree, allocated: HashSet::from([start]), new: Vec::new() }
    }

    fn take_new(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.new)
    }

    /// Allocates every reachable target; returns the ones it could not reach.
    fn walk(&mut self, targets: &[u32]) -> Vec<u32> {
        let mut remaining: HashSet<u32> = targets.iter().copied().filter(|t| !self.allocated.contains(t)).collect();
        while !remaining.is_empty() {
            // Multi-source BFS from everything allocated, only through remaining targets.
            let mut parent: HashMap<u32, u32> = HashMap::new();
            let mut dist: HashMap<u32, u32> = HashMap::new();
            let mut sources: Vec<u32> = self.allocated.iter().copied().collect();
            sources.sort_unstable(); // deterministic tie-breaks
            let mut queue: VecDeque<u32> = sources.into();
            while let Some(cur) = queue.pop_front() {
                let d = dist.get(&cur).copied().unwrap_or(0);
                for &nb in &self.tree.nodes[&cur].neighbors {
                    if remaining.contains(&nb) && !dist.contains_key(&nb) && self.tree.nodes[&nb].kind != NodeKind::Mastery {
                        dist.insert(nb, d + 1);
                        parent.insert(nb, cur);
                        queue.push_back(nb);
                    }
                }
            }
            let important = |id: &u32| {
                matches!(self.tree.nodes[id].kind, NodeKind::Notable | NodeKind::Keystone | NodeKind::JewelSocket)
            };
            let best = dist
                .keys()
                .copied()
                .min_by_key(|id| (!important(id), dist[id], *id));
            let Some(best) = best else { break };
            let mut path = vec![best];
            let mut cur = best;
            while let Some(&p) = parent.get(&cur) {
                if self.allocated.contains(&p) {
                    break;
                }
                path.push(p);
                cur = p;
            }
            for id in path.into_iter().rev() {
                self.allocated.insert(id);
                remaining.remove(&id);
                self.new.push(id);
            }
        }
        let mut left: Vec<u32> = remaining.into_iter().collect();
        left.sort_unstable();
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pob::TreeSpec;

    fn mini() -> PassiveTree {
        PassiveTree::from_json(include_str!("../tests/fixtures/mini.json")).unwrap()
    }

    fn spec(title: &str, nodes: &[u32]) -> TreeSpec {
        TreeSpec { title: title.into(), tree_version: "3_30".into(), nodes: nodes.to_vec(), mastery_effects: vec![] }
    }

    fn build(specs: Vec<TreeSpec>) -> PobBuild {
        PobBuild { class_name: "Shadow".into(), ascendancy: Some("Trickster".into()), level: 90, specs, ..Default::default() }
    }

    fn ids(steps: &[PlanStep]) -> Vec<u32> {
        steps.iter().map(|s| s.node_id).collect()
    }

    #[test]
    fn follows_specs_in_order() {
        let p = build_plan(&mini(), &build(vec![spec("Lv 30", &[1, 2, 3]), spec("Cuối", &[1, 2, 3, 4, 5, 6, 7])]));
        assert_eq!(ids(&p.steps), vec![2, 3, 4, 5, 6, 7]);
        assert_eq!(p.steps[1].checkpoint, "Lv 30");
        assert_eq!(p.steps[2].checkpoint, "Cuối");
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }

    #[test]
    fn each_step_connected() {
        let t = mini();
        let p = build_plan(&t, &build(vec![spec("x", &[1, 2, 3, 4, 5, 6, 7])]));
        let mut have = vec![1u32];
        for s in &p.steps {
            assert!(t.nodes[&s.node_id].neighbors.iter().any(|n| have.contains(n)), "{} not connected", s.node_id);
            have.push(s.node_id);
        }
    }

    #[test]
    fn nearest_notable_first() {
        let p = build_plan(&mini(), &build(vec![spec("x", &[7, 6, 5, 4, 3, 2])]));
        assert_eq!(ids(&p.steps), vec![2, 3, 4, 5, 6, 7]);
        assert_eq!(p.steps[1].name, "Near");
        assert_eq!(p.steps[1].kind, NodeKind::Notable);
    }

    #[test]
    fn ascendancy_separate() {
        let p = build_plan(&mini(), &build(vec![spec("x", &[1, 2, 20, 21, 22])]));
        assert_eq!(ids(&p.steps), vec![2]);
        assert_eq!(ids(&p.ascendancy_steps), vec![21, 22]);
    }

    #[test]
    fn unknown_nodes_warned() {
        let mut s = spec("x", &[2, 9999, 70000]);
        s.tree_version = "3_25".into();
        let p = build_plan(&mini(), &build(vec![s]));
        assert_eq!(ids(&p.steps), vec![2]);
        assert!(p.warnings.iter().any(|w| w.contains("9999")));
        assert!(p.warnings.iter().any(|w| w.contains("cluster jewel")));
        assert!(p.warnings.iter().any(|w| w.contains("3_25")));
    }

    #[test]
    fn unreachable_node_warned() {
        let p = build_plan(&mini(), &build(vec![spec("x", &[2, 30])]));
        assert_eq!(ids(&p.steps), vec![2]);
        assert!(p.warnings.iter().any(|w| w.contains("Island")));
    }

    #[test]
    fn class_start_excluded() {
        let p = build_plan(&mini(), &build(vec![spec("x", &[1, 2])]));
        assert!(!ids(&p.steps).contains(&1));
    }

    #[test]
    fn mastery_after_first_notable_in_group() {
        let mut s = spec("x", &[1, 2, 3, 8]);
        s.mastery_effects = vec![(8, 100)];
        let p = build_plan(&mini(), &build(vec![s]));
        assert_eq!(ids(&p.steps), vec![2, 3, 8]);
        assert_eq!(p.steps[2].kind, NodeKind::Mastery);
        assert!(p.steps[2].name.contains("+10 to maximum Life"), "{}", p.steps[2].name);
    }

    #[test]
    fn unknown_class_warned() {
        let mut b = build(vec![spec("x", &[2])]);
        b.class_name = "Monk".into();
        let p = build_plan(&mini(), &b);
        assert!(p.steps.is_empty());
        assert!(p.warnings.iter().any(|w| w.contains("Monk")));
    }
}
