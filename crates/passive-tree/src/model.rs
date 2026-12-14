use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Small,
    Notable,
    Keystone,
    JewelSocket,
    Mastery,
    ClassStart,
    AscendancyStart,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteryEffect {
    pub id: u32,
    pub stats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: u32,
    pub name: String,
    pub kind: NodeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascendancy: Option<String>,
    pub group: u32,
    pub x: f32,
    pub y: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stats: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neighbors: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mastery_effects: Vec<MasteryEffect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassiveTree {
    pub version: String,
    pub nodes: HashMap<u32, Node>,
    pub class_starts: HashMap<String, u32>,
}

impl PassiveTree {
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// The POE1 3.30 tree shipped with the app.
    pub fn bundled() -> &'static PassiveTree {
        static TREE: OnceLock<PassiveTree> = OnceLock::new();
        TREE.get_or_init(|| {
            PassiveTree::from_json(include_str!("../data/tree-3_30.json")).expect("bundled tree is valid")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn mini() -> PassiveTree {
        PassiveTree::from_json(include_str!("../tests/fixtures/mini.json")).unwrap()
    }

    #[test]
    fn loads_mini() {
        let t = mini();
        assert_eq!(t.class_starts["Shadow"], 1);
        assert_eq!(t.nodes[&3].kind, NodeKind::Notable);
        assert_eq!(t.nodes[&8].mastery_effects[0].id, 100);
    }

    #[test]
    fn bundled_has_shadow_start() {
        let t = PassiveTree::bundled();
        assert_eq!(t.class_starts["Shadow"], 44683);
        let n = &t.nodes[&44683];
        assert_eq!(n.kind, NodeKind::ClassStart);
        for id in [38129, 45272] {
            assert!(n.neighbors.contains(&id), "missing {id}");
        }
    }

    #[test]
    fn bundled_has_all_seven_classes() {
        let t = PassiveTree::bundled();
        for c in ["Scion", "Marauder", "Ranger", "Witch", "Duelist", "Templar", "Shadow"] {
            assert!(t.class_starts.contains_key(c), "missing {c}");
        }
    }

    #[test]
    fn edges_are_symmetric() {
        let t = PassiveTree::bundled();
        for n in t.nodes.values() {
            for m in &n.neighbors {
                assert!(t.nodes[m].neighbors.contains(&n.id), "{} -> {} not symmetric", n.id, m);
            }
        }
    }

    #[test]
    fn mastery_has_effects() {
        let t = PassiveTree::bundled();
        let m = &t.nodes[&10141];
        assert_eq!(m.kind, NodeKind::Mastery);
        assert!(m.mastery_effects.iter().any(|e| e.id == 19002));
    }

    #[test]
    fn bundled_counts() {
        let t = PassiveTree::bundled();
        assert!(t.nodes.values().filter(|n| n.kind == NodeKind::Notable).count() > 500);
        assert!(t.version.starts_with("3_30@"));
    }

    #[test]
    fn ascendancy_not_linked_to_main_tree() {
        let t = PassiveTree::bundled();
        for n in t.nodes.values() {
            for m in &n.neighbors {
                assert_eq!(n.ascendancy.is_some(), t.nodes[m].ascendancy.is_some(), "{} <-> {}", n.id, m);
            }
        }
    }
}
