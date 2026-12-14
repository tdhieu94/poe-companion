use crate::{NodeKind, PassiveTree, Plan};
use std::collections::HashMap;
use std::fmt::Write;

const MARGIN: f32 = 300.0;

/// A small picture of the part of the tree around the plan's progress:
/// done steps, the `highlight`ed next steps, and the edges between them.
pub fn render_svg(tree: &PassiveTree, plan: &Plan, done: &[bool], highlight: &[u32], size_px: u32) -> String {
    let mut class: HashMap<u32, &str> = HashMap::new();
    if let Some(&start) = tree.class_starts.get(&plan.class_name) {
        class.insert(start, "done");
    }
    for (i, s) in plan.steps.iter().enumerate() {
        if done.get(i).copied().unwrap_or(false) {
            class.insert(s.node_id, "done");
        }
    }
    for id in highlight {
        class.insert(*id, "next");
    }
    let pts: Vec<(f32, f32)> = class.keys().filter_map(|id| tree.nodes.get(id)).map(|n| (n.x, n.y)).collect();
    if pts.is_empty() {
        return format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size_px}" height="{size_px}"></svg>"#);
    }
    let min_x = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min) - MARGIN;
    let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min) - MARGIN;
    let max_x = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max) + MARGIN;
    let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max) + MARGIN;
    let inside = |x: f32, y: f32| x >= min_x && x <= max_x && y >= min_y && y <= max_y;
    let mut shown: Vec<&crate::Node> =
        tree.nodes.values().filter(|n| n.ascendancy.is_none() && n.kind != NodeKind::Mastery && inside(n.x, n.y)).collect();
    shown.sort_by_key(|n| n.id);

    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size_px}" height="{size_px}" viewBox="{} {} {} {}">"#,
        min_x, min_y, max_x - min_x, max_y - min_y
    );
    out.push_str(r#"<style>line{stroke:#555;stroke-width:12}line.on{stroke:#c9a64a}circle{fill:#333}circle.done{fill:#c9a64a}circle.next{fill:#4ade80}</style>"#);
    for n in &shown {
        for nb in n.neighbors.iter().filter(|nb| **nb > n.id) {
            let Some(m) = tree.nodes.get(nb) else { continue };
            if !inside(m.x, m.y) || m.kind == NodeKind::Mastery {
                continue;
            }
            let on = class.contains_key(&n.id) && class.contains_key(nb);
            let _ = write!(out, r#"<line x1="{}" y1="{}" x2="{}" y2="{}"{}/>"#, n.x, n.y, m.x, m.y, if on { r#" class="on""# } else { "" });
        }
    }
    for n in &shown {
        let r = match n.kind {
            NodeKind::Notable | NodeKind::JewelSocket => 45,
            NodeKind::Keystone | NodeKind::ClassStart => 60,
            _ => 28,
        };
        let cls = class.get(&n.id).copied().unwrap_or("other");
        let _ = write!(
            out,
            r#"<circle data-id="{}" class="{}" cx="{}" cy="{}" r="{}"><title>{}</title></circle>"#,
            n.id, cls, n.x, n.y, r, escape(&n.name)
        );
    }
    out.push_str("</svg>");
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NodeKind, PlanStep};

    fn mini() -> PassiveTree {
        PassiveTree::from_json(include_str!("../tests/fixtures/mini.json")).unwrap()
    }

    fn plan() -> Plan {
        let st = |id, n: &str| PlanStep { node_id: id, name: n.into(), kind: NodeKind::Small, checkpoint: "x".into() };
        Plan { class_name: "Shadow".into(), steps: vec![st(2, "Int"), st(3, "Near"), st(4, "Dex")], ascendancy_steps: vec![], warnings: vec![] }
    }

    #[test]
    fn svg_contains_highlight() {
        let svg = render_svg(&mini(), &plan(), &[true, false, false], &[3, 4], 240);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains(r#"data-id="3" class="next""#), "{svg}");
        assert!(svg.contains(r#"data-id="2" class="done""#), "{svg}");
        assert!(svg.contains(r#"width="240""#));
    }

    #[test]
    fn viewbox_wraps_done_and_highlight_with_margin() {
        // nodes 2 (100,0), 3 (200,0), 4 (0,100) + class start (0,0); margin 300
        let svg = render_svg(&mini(), &plan(), &[true, false, false], &[3, 4], 240);
        assert!(svg.contains(r#"viewBox="-300 -300 800 700""#), "{svg}");
    }

    #[test]
    fn escapes_names() {
        let mut t = mini();
        t.nodes.get_mut(&3).unwrap().name = "<b>&".into();
        let svg = render_svg(&t, &plan(), &[false; 3], &[3], 100);
        assert!(!svg.contains("<b>&"));
    }
}
