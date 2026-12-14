//! Checks every catalog link really serves a valid PoB code. Needs internet:
//! `cargo test -p build-guide --test catalog_live -- --ignored --nocapture` (runs in CI).
use build_guide::*;

#[test]
#[ignore]
fn catalog_links_live() {
    let mut bad = vec![];
    for (i, e) in catalog().iter().enumerate() {
        // pobb.in rate-limits bursts (429): space the requests out.
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        match fetch_code(&e.pob_url).map_err(|x| x.to_string()).and_then(|c| pob::decode_build_code(&c).map_err(|x| x.to_string())) {
            Ok(b) => {
                println!("== {} | class {} / {:?} | lvl {}", e.id, b.class_name, b.ascendancy, b.level);
                println!("   specs: {:?}", b.specs.iter().map(|s| &s.title).collect::<Vec<_>>());
                println!("   items: {:?}", b.item_sets.iter().map(|s| &s.title).collect::<Vec<_>>());
                println!("   skills: {:?}", b.skill_sets.iter().map(|s| &s.title).collect::<Vec<_>>());
                if b.class_name != e.class {
                    bad.push(format!("{}: class {} != {}", e.id, b.class_name, e.class));
                }
                if b.ascendancy.as_ref().is_some_and(|a| *a != e.ascendancy) {
                    bad.push(format!("{}: ascendancy {:?} != {}", e.id, b.ascendancy, e.ascendancy));
                }
                let g = make_guide_with_hint(&e.id, &b, &e.stages, e.defense, Some(&e.main_skill));
                for s in &g.stages {
                    println!("   stage {}-{} {:?}: main {:?}, gear {}, jewels {}", s.stage.from_level, s.stage.to_level, s.stage.title, s.main_skill, s.gear.len(), s.jewels.len());
                }
            }
            Err(err) => bad.push(format!("{}: {err}", e.id)),
        }
    }
    assert!(bad.is_empty(), "catalog problems:\n{}", bad.join("\n"));
}
