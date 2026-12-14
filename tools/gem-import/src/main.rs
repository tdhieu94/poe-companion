//! Converts PoB's POE1 `src/Data/Gems.lua` into the gem JSON bundled with the app.
//! Usage: cargo run -p gem-import -- <Gems.lua> <out.json>
use build_guide::GemInfo;
use mlua::{Lua, Table, Value};

fn main() -> mlua::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, src, out] = args.as_slice() else {
        eprintln!("usage: gem-import <Gems.lua> <out.json>");
        std::process::exit(2);
    };
    let lua = Lua::new();
    let root: Table = lua.load(std::fs::read_to_string(src)?).eval()?;
    let mut gems: Vec<GemInfo> = Vec::new();
    for pair in root.pairs::<Value, Table>() {
        let (_, g) = pair?;
        let Some(name): Option<String> = g.get("name")? else { continue };
        let mut tags: Vec<String> = Vec::new();
        if let Some(t) = g.get::<Option<Table>>("tags")? {
            for kv in t.pairs::<String, bool>() {
                let (k, v) = kv?;
                if v {
                    tags.push(k.to_lowercase());
                }
            }
        }
        tags.sort();
        let support = tags.iter().any(|t| t == "support");
        if !gems.iter().any(|x| x.name == name) {
            gems.push(GemInfo { name, tags, support });
        }
    }
    gems.sort_by(|a, b| a.name.cmp(&b.name));
    std::fs::write(out, serde_json::to_string(&gems).expect("serialize"))?;
    eprintln!("wrote {} gems", gems.len());
    Ok(())
}
