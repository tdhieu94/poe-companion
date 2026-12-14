use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Gem { pub name: String, pub level: u32, pub quality: u32, pub enabled: bool }

#[derive(Debug, Clone, Serialize)]
pub struct SkillGroup { pub slot: Option<String>, pub label: Option<String>, pub enabled: bool, pub gems: Vec<Gem>, pub main_active: usize }

#[derive(Debug, Clone, Serialize)]
pub struct SkillSet { pub title: String, pub groups: Vec<SkillGroup> }
