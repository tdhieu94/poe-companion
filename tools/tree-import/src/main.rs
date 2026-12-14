//! Converts Path of Building's POE1 `src/TreeData/<ver>/tree.lua` into the
//! compact JSON bundled with the app.
//!
//! Usage: cargo run -p tree-import -- <tree.lua> <out.json> <version label, e.g. 3_30@55021d35>
use mlua::{Lua, Table, Value};
use passive_tree::{MasteryEffect, Node, NodeKind, PassiveTree};
use std::collections::HashMap;

const ANGLES_16: [f64; 16] = [0., 30., 45., 60., 90., 120., 135., 150., 180., 210., 225., 240., 270., 300., 315., 330.];
const ANGLES_40: [f64; 40] = [
    0., 10., 20., 30., 40., 45., 50., 60., 70., 80., 90., 100., 110., 120., 130., 135., 140., 150., 160., 170., 180.,
    190., 200., 210., 220., 225., 230., 240., 250., 260., 270., 280., 290., 300., 310., 315., 320., 330., 340., 350.,
];

fn orbit_degrees(skills_in_orbit: u32, index: u32) -> f64 {
    match skills_in_orbit {
        16 => ANGLES_16[index as usize],
        40 => ANGLES_40[index as usize],
        n => 360.0 * index as f64 / n as f64,
    }
}

fn strings(t: &Table, key: &str) -> Vec<String> {
    t.get::<Option<Vec<String>>>(key).ok().flatten().unwrap_or_default()
}

fn flag(t: &Table, key: &str) -> bool {
    t.get::<Option<bool>>(key).ok().flatten().unwrap_or(false)
}

fn main() -> mlua::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (src, out, version) = match args.as_slice() {
        [_, s, o, v] => (s, o, v),
        _ => {
            eprintln!("usage: tree-import <tree.lua> <out.json> <version>");
            std::process::exit(2);
        }
    };
    let lua = Lua::new();
    let root: Table = lua.load(std::fs::read_to_string(src)?).eval()?;
    let constants: Table = root.get("constants")?;
    let radii: Vec<f64> = constants.get("orbitRadii")?;
    let per_orbit: Vec<u32> = constants.get("skillsPerOrbit")?;
    let groups: Table = root.get("groups")?;
    let classes: Vec<Table> = root.get("classes")?;

    let mut nodes: HashMap<u32, Node> = HashMap::new();
    let mut raw_edges: Vec<(u32, u32)> = Vec::new();
    let mut class_starts = HashMap::new();

    for pair in root.get::<Table>("nodes")?.pairs::<Value, Table>() {
        let (key, n) = pair?;
        // The tree also has a non-numeric "root" entry: not a real node.
        let Some(id) = key.as_integer().and_then(|i| u32::try_from(i).ok()) else { continue };
        let name: Option<String> = n.get("name")?;
        let group_id: Option<u32> = n.get("group")?;
        let (Some(name), Some(group_id)) = (name, group_id) else { continue };
        if flag(&n, "isProxy") || flag(&n, "isOnlyImage") {
            continue;
        }
        let group: Table = groups.get(group_id)?;
        let orbit: usize = n.get::<Option<usize>>("orbit")?.unwrap_or(0);
        let orbit_index: u32 = n.get::<Option<u32>>("orbitIndex")?.unwrap_or(0);
        let r = radii[orbit];
        let a = orbit_degrees(per_orbit[orbit], orbit_index).to_radians();
        let gx: f64 = group.get("x")?;
        let gy: f64 = group.get("y")?;

        let class_start: Option<usize> = n.get("classStartIndex")?;
        let kind = if let Some(k) = class_start {
            let cname: String = classes[k].get("name")?;
            class_starts.insert(cname, id);
            NodeKind::ClassStart
        } else if flag(&n, "isAscendancyStart") {
            NodeKind::AscendancyStart
        } else if flag(&n, "isMastery") {
            NodeKind::Mastery
        } else if flag(&n, "isKeystone") {
            NodeKind::Keystone
        } else if flag(&n, "isJewelSocket") {
            NodeKind::JewelSocket
        } else if flag(&n, "isNotable") {
            NodeKind::Notable
        } else {
            NodeKind::Small
        };

        let mut mastery_effects = Vec::new();
        if let Some(effects) = n.get::<Option<Vec<Table>>>("masteryEffects")? {
            for e in effects {
                mastery_effects.push(MasteryEffect { id: e.get("effect")?, stats: strings(&e, "stats") });
            }
        }
        for key in ["out", "in"] {
            for other in strings(&n, key) {
                if let Ok(o) = other.parse::<u32>() {
                    raw_edges.push((id, o));
                }
            }
        }
        nodes.insert(
            id,
            Node {
                id,
                name,
                kind,
                ascendancy: n.get("ascendancyName")?,
                group: group_id,
                x: (gx + r * a.sin()) as f32,
                y: (gy - r * a.cos()) as f32,
                stats: strings(&n, "stats"),
                neighbors: Vec::new(),
                mastery_effects,
            },
        );
    }

    // Undirected edges between known nodes. Main tree ↔ ascendancy links
    // (class start to ascendancy start) are only drawn, never walked.
    for (a, b) in raw_edges {
        let (Some(na), Some(nb)) = (nodes.get(&a), nodes.get(&b)) else { continue };
        if a == b || na.ascendancy.is_some() != nb.ascendancy.is_some() {
            continue;
        }
        for (x, y) in [(a, b), (b, a)] {
            let n = nodes.get_mut(&x).unwrap();
            if !n.neighbors.contains(&y) {
                n.neighbors.push(y);
            }
        }
    }
    for n in nodes.values_mut() {
        n.neighbors.sort_unstable();
    }

    let tree = PassiveTree { version: version.clone(), nodes, class_starts };
    std::fs::write(out, serde_json::to_string(&tree).expect("serialize"))?;
    eprintln!("wrote {} nodes, {} classes to {out}", tree.nodes.len(), tree.class_starts.len());
    Ok(())
}
