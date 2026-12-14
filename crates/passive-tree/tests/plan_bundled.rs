use passive_tree::{build_plan, NodeKind, PassiveTree};
use pob::{PobBuild, TreeSpec};

/// A Shadow build allocating everything within 4 steps of the start.
#[test]
fn shadow_plan_on_real_tree() {
    let t = PassiveTree::bundled();
    let start = t.class_starts["Shadow"];
    let mut nodes = vec![start];
    let mut frontier = vec![start];
    for _ in 0..4 {
        let mut next = vec![];
        for id in &frontier {
            for nb in &t.nodes[id].neighbors {
                let n = &t.nodes[nb];
                if n.ascendancy.is_none() && n.kind != NodeKind::Mastery && n.kind != NodeKind::ClassStart && !nodes.contains(nb) {
                    nodes.push(*nb);
                    next.push(*nb);
                }
            }
        }
        frontier = next;
    }
    let build = PobBuild {
        class_name: "Shadow".into(),
        ascendancy: Some("Trickster".into()),
        level: 20,
        specs: vec![TreeSpec { title: "Lv 20".into(), tree_version: "3_30".into(), nodes: nodes.clone(), mastery_effects: vec![] }],
        ..Default::default()
    };
    let plan = build_plan(t, &build);
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    assert_eq!(plan.steps.len(), nodes.len() - 1);
    let mut have = vec![start];
    for s in &plan.steps {
        assert!(t.nodes[&s.node_id].neighbors.iter().any(|n| have.contains(n)));
        have.push(s.node_id);
    }
}
