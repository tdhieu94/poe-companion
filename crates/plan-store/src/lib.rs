//! Saves leveling plans and which steps are done, per character, in SQLite.
use passive_tree::{NodeKind, Plan, PlanStep};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct StoredPlan {
    pub id: i64,
    pub character: Option<String>,
    pub title: String,
    pub plan: Plan,
    pub done: Vec<bool>,
}

pub struct PlanStore {
    conn: Connection,
}

impl PlanStore {
    /// Opens (or creates) the database. `":memory:"` works for tests.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS plans (
                id INTEGER PRIMARY KEY,
                title TEXT NOT NULL,
                character TEXT,
                plan_json TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                active INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE IF NOT EXISTS plan_done (
                plan_id INTEGER NOT NULL REFERENCES plans(id),
                idx INTEGER NOT NULL,
                PRIMARY KEY (plan_id, idx)
            );
            CREATE TABLE IF NOT EXISTS pob_cache (url TEXT PRIMARY KEY, code TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS character_builds (character TEXT PRIMARY KEY, entry_id TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS custom_builds (
                id TEXT PRIMARY KEY, entry_json TEXT NOT NULL, added INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS characters (
                name TEXT PRIMARY KEY, class TEXT NOT NULL, level INTEGER NOT NULL, seen INTEGER NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    /// Saves a plan and makes it the active one for `character` (or for
    /// "any character" when `None`), deactivating the previous one.
    pub fn save(&self, title: &str, character: Option<&str>, plan: &Plan) -> rusqlite::Result<i64> {
        let json = serde_json::to_string(plan).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        self.conn.execute("UPDATE plans SET active = 0 WHERE character IS ?1", params![character])?;
        self.conn.execute(
            "INSERT INTO plans (title, character, plan_json) VALUES (?1, ?2, ?3)",
            params![title, character, json],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// The active plan bound to exactly this character name.
    pub fn active_for(&self, character: &str) -> rusqlite::Result<Option<StoredPlan>> {
        self.find("active = 1 AND character = ?1 ORDER BY id DESC LIMIT 1", params![character])
    }

    /// The active plan not bound to any character.
    pub fn active_any(&self) -> rusqlite::Result<Option<StoredPlan>> {
        self.find("active = 1 AND character IS NULL ORDER BY id DESC LIMIT 1", params![])
    }

    /// The newest active plan, whoever it is bound to.
    pub fn latest_active(&self) -> rusqlite::Result<Option<StoredPlan>> {
        self.find("active = 1 ORDER BY id DESC LIMIT 1", params![])
    }

    pub fn get(&self, plan_id: i64) -> rusqlite::Result<Option<StoredPlan>> {
        self.find("id = ?1", params![plan_id])
    }

    pub fn set_done(&self, plan_id: i64, step_index: usize, done: bool) -> rusqlite::Result<()> {
        let p = self.get(plan_id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        if step_index >= p.plan.steps.len() {
            return Err(rusqlite::Error::InvalidParameterName(format!("step {step_index} out of range")));
        }
        if done {
            self.conn.execute("INSERT OR IGNORE INTO plan_done (plan_id, idx) VALUES (?1, ?2)", params![plan_id, step_index as i64])?;
        } else {
            self.conn.execute("DELETE FROM plan_done WHERE plan_id = ?1 AND idx = ?2", params![plan_id, step_index as i64])?;
        }
        Ok(())
    }

    /// The first `n` steps not yet marked done, with their indexes.
    pub fn next_steps(&self, plan_id: i64, n: usize) -> rusqlite::Result<Vec<(usize, PlanStep)>> {
        let Some(p) = self.get(plan_id)? else { return Ok(vec![]) };
        Ok(p.plan.steps.into_iter().enumerate().filter(|(i, _)| !p.done[*i]).take(n).collect())
    }

    /// Name of the next notable/keystone not yet done and how many points
    /// (including itself) it takes to get there.
    pub fn points_to_next_notable(&self, plan_id: i64) -> rusqlite::Result<Option<(String, usize)>> {
        let Some(p) = self.get(plan_id)? else { return Ok(None) };
        let mut points = 0;
        for (i, s) in p.plan.steps.iter().enumerate() {
            if p.done[i] {
                continue;
            }
            points += 1;
            if matches!(s.kind, NodeKind::Notable | NodeKind::Keystone) {
                return Ok(Some((s.name.clone(), points)));
            }
        }
        Ok(None)
    }

    /// Like `save` for `character`, but keeps the active plan (and its ticked
    /// steps) when it has the same title and the same steps.
    pub fn save_if_changed(&self, title: &str, character: &str, plan: &Plan) -> rusqlite::Result<i64> {
        if let Some(p) = self.active_for(character)? {
            if p.title == title && p.plan.steps == plan.steps && p.plan.ascendancy_steps == plan.ascendancy_steps {
                return Ok(p.id);
            }
        }
        self.save(title, Some(character), plan)
    }

    /// Makes the ticks match the passives taken in game: steps whose node is
    /// in `taken` are done, the others are not. Returns (ticked, unticked).
    pub fn sync_allocated(&self, plan_id: i64, taken: &std::collections::HashSet<u32>) -> rusqlite::Result<(usize, usize)> {
        let p = self.get(plan_id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let (mut ticked, mut unticked) = (0, 0);
        for (i, step) in p.plan.steps.iter().enumerate() {
            let want = taken.contains(&step.node_id);
            if want != p.done[i] {
                self.set_done(plan_id, i, want)?;
                if want { ticked += 1 } else { unticked += 1 }
            }
        }
        Ok((ticked, unticked))
    }

    pub fn cache_pob(&self, url: &str, code: &str) -> rusqlite::Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO pob_cache (url, code) VALUES (?1, ?2)", params![url, code])?;
        Ok(())
    }

    pub fn cached_pob(&self, url: &str) -> rusqlite::Result<Option<String>> {
        self.conn.query_row("SELECT code FROM pob_cache WHERE url = ?1", params![url], |r| r.get(0)).optional()
    }

    /// The build library entry `character` follows; replaces any earlier choice.
    pub fn choose_build(&self, character: &str, entry_id: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO character_builds (character, entry_id) VALUES (?1, ?2)",
            params![character, entry_id],
        )?;
        Ok(())
    }

    pub fn chosen_build(&self, character: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row("SELECT entry_id FROM character_builds WHERE character = ?1", params![character], |r| r.get(0))
            .optional()
    }

    /// Records a character seen in the log (level-up), most recent last.
    pub fn see_character(&self, name: &str, class: &str, level: u32) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO characters (name, class, level, seen)
             VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(seen), 0) + 1 FROM characters))",
            params![name, class, level],
        )?;
        Ok(())
    }

    /// (name, class, level), most recently seen first.
    pub fn characters(&self) -> rusqlite::Result<Vec<(String, String, u32)>> {
        let mut st = self.conn.prepare("SELECT name, class, level FROM characters ORDER BY seen DESC")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect()
    }

    /// A build the user added by link (a serialized catalog entry).
    pub fn add_custom_build(&self, id: &str, entry_json: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO custom_builds (id, entry_json, added)
             VALUES (?1, ?2, (SELECT COALESCE(MAX(added), 0) + 1 FROM custom_builds))",
            params![id, entry_json],
        )?;
        Ok(())
    }

    /// Custom builds' JSON, oldest first.
    pub fn custom_builds(&self) -> rusqlite::Result<Vec<String>> {
        let mut st = self.conn.prepare("SELECT entry_json FROM custom_builds ORDER BY added")?;
        let rows = st.query_map([], |r| r.get(0))?;
        rows.collect()
    }

    fn find(&self, where_sql: &str, args: impl rusqlite::Params) -> rusqlite::Result<Option<StoredPlan>> {
        let row = self
            .conn
            .query_row(
                &format!("SELECT id, title, character, plan_json FROM plans WHERE {where_sql}"),
                args,
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)),
            )
            .optional()?;
        let Some((id, title, character, json)) = row else { return Ok(None) };
        let plan: Plan = serde_json::from_str(&json)
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e)))?;
        let mut done = vec![false; plan.steps.len()];
        let mut stmt = self.conn.prepare("SELECT idx FROM plan_done WHERE plan_id = ?1")?;
        for idx in stmt.query_map(params![id], |r| r.get::<_, i64>(0))? {
            if let Some(d) = done.get_mut(idx? as usize) {
                *d = true;
            }
        }
        Ok(Some(StoredPlan { id, character, title, plan, done }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(id: u32, name: &str, kind: NodeKind) -> PlanStep {
        PlanStep { node_id: id, name: name.into(), kind, checkpoint: "x".into() }
    }

    fn plan() -> Plan {
        Plan {
            class_name: "Shadow".into(),
            steps: vec![
                st(1, "a", NodeKind::Small),
                st(2, "b", NodeKind::Small),
                st(3, "Heart", NodeKind::Notable),
                st(4, "c", NodeKind::Small),
                st(5, "d", NodeKind::Small),
            ],
            ascendancy_steps: vec![],
            warnings: vec![],
        }
    }

    fn mem() -> PlanStore {
        PlanStore::open(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn save_and_load_roundtrip() {
        let s = mem();
        let id = s.save("Build A", Some("Hieu"), &plan()).unwrap();
        let p = s.active_for("Hieu").unwrap().unwrap();
        assert_eq!(p.id, id);
        assert_eq!(p.title, "Build A");
        assert_eq!(p.plan.steps.len(), 5);
        assert_eq!(p.done, vec![false; 5]);
    }

    #[test]
    fn set_done_persists() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("plans.sqlite");
        let id = {
            let s = PlanStore::open(&path).unwrap();
            let id = s.save("A", None, &plan()).unwrap();
            s.set_done(id, 1, true).unwrap();
            id
        };
        let s = PlanStore::open(&path).unwrap();
        assert_eq!(s.get(id).unwrap().unwrap().done, vec![false, true, false, false, false]);
        s.set_done(id, 1, false).unwrap();
        assert_eq!(s.get(id).unwrap().unwrap().done, vec![false; 5]);
    }

    #[test]
    fn next_steps_skips_done() {
        let s = mem();
        let id = s.save("A", None, &plan()).unwrap();
        s.set_done(id, 0, true).unwrap();
        s.set_done(id, 1, true).unwrap();
        let idx: Vec<usize> = s.next_steps(id, 3).unwrap().into_iter().map(|(i, _)| i).collect();
        assert_eq!(idx, vec![2, 3, 4]);
    }

    #[test]
    fn character_binding() {
        let s = mem();
        s.save("Mine", Some("Hieu"), &plan()).unwrap();
        assert!(s.active_for("Khac").unwrap().is_none());
        let any = s.save("Any", None, &plan()).unwrap();
        assert_eq!(s.active_any().unwrap().unwrap().id, any);
        assert!(s.active_for("Khac").unwrap().is_none());
        assert_eq!(s.active_for("Hieu").unwrap().unwrap().title, "Mine");
    }

    #[test]
    fn newer_plan_replaces_active() {
        let s = mem();
        s.save("Old", Some("Hieu"), &plan()).unwrap();
        s.save("New", Some("Hieu"), &plan()).unwrap();
        assert_eq!(s.active_for("Hieu").unwrap().unwrap().title, "New");
    }

    #[test]
    fn points_to_next_notable() {
        let s = mem();
        let id = s.save("A", None, &plan()).unwrap();
        assert_eq!(s.points_to_next_notable(id).unwrap(), Some(("Heart".into(), 3)));
        s.set_done(id, 0, true).unwrap();
        assert_eq!(s.points_to_next_notable(id).unwrap(), Some(("Heart".into(), 2)));
        s.set_done(id, 2, true).unwrap();
        assert_eq!(s.points_to_next_notable(id).unwrap(), None);
    }

    #[test]
    fn latest_active_any_binding() {
        let s = mem();
        assert!(s.latest_active().unwrap().is_none());
        s.save("Any", None, &plan()).unwrap();
        s.save("Mine", Some("Hieu"), &plan()).unwrap();
        assert_eq!(s.latest_active().unwrap().unwrap().title, "Mine");
    }

    #[test]
    fn set_done_out_of_range_is_error() {
        let s = mem();
        let id = s.save("A", None, &plan()).unwrap();
        assert!(s.set_done(id, 99, true).is_err());
    }

    #[test]
    fn pob_cache_roundtrip() {
        let s = mem();
        assert_eq!(s.cached_pob("https://pobb.in/a").unwrap(), None);
        s.cache_pob("https://pobb.in/a", "CODE1").unwrap();
        s.cache_pob("https://pobb.in/a", "CODE2").unwrap();
        assert_eq!(s.cached_pob("https://pobb.in/a").unwrap().as_deref(), Some("CODE2"));
    }

    #[test]
    fn no_build_chosen_returns_none() {
        let s = mem();
        s.choose_build("Other", "rf-chieftain").unwrap();
        assert_eq!(s.chosen_build("Hieu").unwrap(), None);
    }

    #[test]
    fn choose_build_replaces_previous() {
        let s = mem();
        s.choose_build("Hieu", "rf-chieftain").unwrap();
        s.choose_build("Hieu", "srs-necromancer").unwrap();
        assert_eq!(s.chosen_build("Hieu").unwrap().as_deref(), Some("srs-necromancer"));
    }

    #[test]
    fn characters_newest_first() {
        let s = mem();
        s.see_character("A", "Witch", 10).unwrap();
        s.see_character("B", "Marauder", 5).unwrap();
        s.see_character("A", "Witch", 11).unwrap();
        assert_eq!(
            s.characters().unwrap(),
            vec![("A".to_string(), "Witch".to_string(), 11), ("B".to_string(), "Marauder".to_string(), 5)]
        );
    }

    #[test]
    fn custom_builds_roundtrip() {
        let s = mem();
        s.add_custom_build("link-1", "{\"a\":1}").unwrap();
        s.add_custom_build("link-2", "{}").unwrap();
        assert_eq!(s.custom_builds().unwrap(), vec!["{\"a\":1}".to_string(), "{}".to_string()]);
    }

    #[test]
    fn save_if_changed_keeps_progress() {
        let s = mem();
        let id = s.save_if_changed("RF", "Hieu", &plan()).unwrap();
        s.set_done(id, 0, true).unwrap();
        assert_eq!(s.save_if_changed("RF", "Hieu", &plan()).unwrap(), id);
        assert!(s.get(id).unwrap().unwrap().done[0]);
        let mut other = plan();
        other.steps.pop();
        assert_ne!(s.save_if_changed("RF", "Hieu", &other).unwrap(), id);
    }

    #[test]
    fn sync_allocated_ticks_taken_and_unticks_refunded() {
        let s = mem();
        let id = s.save("t", Some("Hieu"), &plan()).unwrap();
        s.set_done(id, 4, true).unwrap(); // ticked by hand, not taken in game
        let taken: std::collections::HashSet<u32> = [1, 3, 99].into();
        assert_eq!(s.sync_allocated(id, &taken).unwrap(), (2, 1));
        assert_eq!(s.get(id).unwrap().unwrap().done, vec![true, false, true, false, false]);
        assert_eq!(s.sync_allocated(id, &taken).unwrap(), (0, 0));
    }
}
