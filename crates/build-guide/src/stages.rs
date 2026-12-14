//! Maps a guide's PoB sets (tree specs, item sets, skill sets) to level ranges.
use pob::PobBuild;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageRule {
    /// Display name; the match text is used when empty.
    #[serde(default)]
    pub name: String,
    /// PoB set title for this stage: `|`-separated alternatives, tried in
    /// order; each matches a title exactly (case-insensitive) or else as a substring.
    pub title_match: String,
    pub from_level: u32,
    pub to_level: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stage {
    pub title: String,
    pub from_level: u32,
    pub to_level: u32,
    pub spec_index: Option<usize>,
    pub item_set_index: Option<usize>,
    pub skill_set_index: Option<usize>,
}

/// One stage per rule (sorted by level), or, without rules, one stage per set
/// of the most numerous kind, spread evenly over levels 1–100. The first stage
/// always starts at 1 and the last ends at 100.
pub fn build_stages(build: &PobBuild, rules: &[StageRule]) -> Vec<Stage> {
    let specs: Vec<&str> = build.specs.iter().map(|s| s.title.as_str()).collect();
    let items: Vec<&str> = build.item_sets.iter().map(|s| s.title.as_str()).collect();
    let skills: Vec<&str> = build.skill_sets.iter().map(|s| s.title.as_str()).collect();
    let by_pos = |len: usize, i: usize| (len > 0).then(|| i.min(len - 1));
    let pick = |titles: &[&str], m: &str, i: usize| {
        let lower: Vec<String> = titles.iter().map(|t| t.to_lowercase()).collect();
        m.split('|')
            .map(|a| a.trim().to_lowercase())
            .filter(|a| !a.is_empty())
            .find_map(|a| lower.iter().position(|t| *t == a).or_else(|| lower.iter().position(|t| t.contains(&a))))
            .or_else(|| by_pos(titles.len(), i))
    };

    let mut stages: Vec<Stage> = if rules.is_empty() {
        let n = specs.len().max(items.len()).max(skills.len()).max(1);
        let names: &[&str] = if items.len() == n { &items } else if specs.len() == n { &specs } else { &skills };
        (0..n)
            .map(|i| Stage {
                title: names.get(i).map(|t| t.to_string()).unwrap_or_else(|| "Build".into()),
                from_level: 1 + (i * 100 / n) as u32,
                to_level: ((i + 1) * 100 / n) as u32,
                spec_index: by_pos(specs.len(), i),
                item_set_index: by_pos(items.len(), i),
                skill_set_index: by_pos(skills.len(), i),
            })
            .collect()
    } else {
        let mut sorted: Vec<&StageRule> = rules.iter().collect();
        sorted.sort_by_key(|r| r.from_level);
        sorted
            .iter()
            .enumerate()
            .map(|(i, r)| Stage {
                title: if r.name.is_empty() { r.title_match.clone() } else { r.name.clone() },
                from_level: r.from_level,
                to_level: r.to_level,
                spec_index: pick(&specs, &r.title_match, i),
                item_set_index: pick(&items, &r.title_match, i),
                skill_set_index: pick(&skills, &r.title_match, i),
            })
            .collect()
    };
    if let Some(first) = stages.first_mut() {
        first.from_level = 1;
    }
    if let Some(last) = stages.last_mut() {
        last.to_level = 100;
    }
    stages
}

/// The stage with the highest `from_level` not above `level` (0 if none).
pub fn stage_for_level(stages: &[Stage], level: u32) -> usize {
    stages
        .iter()
        .enumerate()
        .filter(|(_, s)| s.from_level <= level)
        .max_by_key(|(i, s)| (s.from_level, *i))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pob::{ItemSet, SkillSet, TreeSpec};

    fn build(specs: &[&str], items: &[&str], skills: &[&str]) -> PobBuild {
        PobBuild {
            specs: specs.iter().map(|t| TreeSpec { title: t.to_string(), tree_version: "3_30".into(), nodes: vec![], mastery_effects: vec![] }).collect(),
            item_sets: items.iter().map(|t| ItemSet { title: t.to_string(), slots: vec![] }).collect(),
            skill_sets: skills.iter().map(|t| SkillSet { title: t.to_string(), groups: vec![] }).collect(),
            ..Default::default()
        }
    }

    fn rule(m: &str, a: u32, b: u32) -> StageRule {
        StageRule { name: String::new(), title_match: m.into(), from_level: a, to_level: b }
    }

    #[test]
    fn rules_match_titles() {
        let b = build(&["Lvl 1-35 Leveling", "Maps endgame"], &["Endgame gear", "Leveling gear"], &["Leveling", "Endgame"]);
        let s = build_stages(&b, &[rule("leveling", 1, 35), rule("endgame", 36, 100)]);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].title, "leveling");
        assert_eq!((s[0].spec_index, s[0].item_set_index, s[0].skill_set_index), (Some(0), Some(1), Some(0)));
        // "endgame" not in spec titles → by position (index 1)
        assert_eq!((s[1].spec_index, s[1].item_set_index, s[1].skill_set_index), (Some(1), Some(0), Some(1)));
    }

    #[test]
    fn missing_title_falls_back_to_position_then_last() {
        let b = build(&["A"], &["X", "Y"], &[]);
        let s = build_stages(&b, &[rule("one", 1, 50), rule("two", 51, 100)]);
        assert_eq!(s[0].spec_index, Some(0));
        assert_eq!(s[1].spec_index, Some(0)); // only one spec → last
        assert_eq!(s[1].item_set_index, Some(1));
        assert_eq!(s[1].skill_set_index, None);
    }

    #[test]
    fn no_rules_splits_evenly() {
        let b = build(&["S1", "S2"], &["I1", "I2", "I3", "I4"], &["K1"]);
        let s = build_stages(&b, &[]);
        assert_eq!(s.len(), 4);
        assert_eq!(s[0].title, "I1");
        assert_eq!((s[0].from_level, s[3].to_level), (1, 100));
        assert!(s.windows(2).all(|w| w[0].to_level + 1 == w[1].from_level));
        assert_eq!(s[3].spec_index, Some(1));
        assert_eq!(s[3].skill_set_index, Some(0));
    }

    #[test]
    fn single_set_one_stage_1_to_100() {
        let s = build_stages(&build(&["Only"], &[], &[]), &[]);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].from_level, s[0].to_level), (1, 100));
        let empty = build_stages(&PobBuild::default(), &[]);
        assert_eq!(empty.len(), 1);
    }

    #[test]
    fn rules_are_widened_to_cover_1_to_100() {
        let s = build_stages(&build(&["a"], &[], &[]), &[rule("a", 10, 60)]);
        assert_eq!((s[0].from_level, s[0].to_level), (1, 100));
    }

    #[test]
    fn level_picks_latest_start() {
        let b = build(&["a", "b"], &[], &[]);
        let s = build_stages(&b, &[rule("a", 1, 40), rule("b", 30, 100)]);
        assert_eq!(stage_for_level(&s, 29), 0);
        assert_eq!(stage_for_level(&s, 35), 1);
        assert_eq!(stage_for_level(&s, 100), 1);
    }

    #[test]
    fn level_above_all_and_below_all() {
        let b = build(&["a", "b"], &[], &[]);
        let s = build_stages(&b, &[rule("b", 50, 80), rule("a", 1, 49)]);
        assert_eq!(stage_for_level(&s, 99), 1);
        assert_eq!(stage_for_level(&s, 0), 0);
        assert_eq!(stage_for_level(&[], 10), 0);
    }

    #[test]
    fn title_match_alternatives_prefer_exact() {
        let b = build(&["Early Endgame", "Endgame"], &["Campaign", "Endgame"], &["Act 10", "Act 1"]);
        let s = build_stages(&b, &[rule("Act 1|Campaign", 1, 50), rule("Nope|Endgame", 51, 100)]);
        assert_eq!((s[0].spec_index, s[0].item_set_index, s[0].skill_set_index), (Some(0), Some(0), Some(1)));
        assert_eq!((s[1].spec_index, s[1].item_set_index), (Some(1), Some(1)));
    }

    #[test]
    fn rule_name_used_as_title() {
        let b = build(&["A"], &[], &[]);
        let mut r = rule("A", 1, 100);
        r.name = "Đầu map".into();
        assert_eq!(build_stages(&b, &[r])[0].title, "Đầu map");
    }
}
