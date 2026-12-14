//! Reads which passives a character has taken from its public profile on
//! pathofexile.com (the same page Path of Building imports from). Read-only:
//! nothing is sent to the game.
use std::collections::HashSet;

/// Address of the character's passive tree on the public profile.
pub fn passive_url(account: &str, character: &str) -> String {
    format!(
        "https://www.pathofexile.com/character-window/get-passive-skills?accountName={}&character={}&realm=pc",
        encode(account.trim()),
        encode(character.trim())
    )
}

/// Node ids from the response's `hashes` (tree) and `hashes_ex` (cluster
/// jewels) lists.
pub fn parse_allocated(json: &str) -> Result<HashSet<u32>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("bad answer: {e}"))?;
    if let Some(err) = v.get("error") {
        let msg = err.get("message").and_then(|m| m.as_str()).unwrap_or("unknown error");
        return Err(msg.to_string());
    }
    let mut ids = HashSet::new();
    for key in ["hashes", "hashes_ex"] {
        if let Some(list) = v.get(key).and_then(|l| l.as_array()) {
            ids.extend(list.iter().filter_map(|x| x.as_u64()).map(|x| x as u32));
        }
    }
    if v.get("hashes").is_none() {
        return Err("no passive tree in the answer".into());
    }
    Ok(ids)
}

/// Downloads and parses the character's taken passives. A hidden profile or
/// a wrong account name comes back as an error message.
pub fn fetch_allocated(account: &str, character: &str) -> Result<HashSet<u32>, String> {
    let resp = ureq::get(&passive_url(account, character))
        .set("User-Agent", "poe-companion/0.1 (personal tool)")
        .timeout(std::time::Duration::from_secs(15))
        .call();
    let body = match resp {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        // 403/404 still carry a JSON error body worth showing.
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            return Err(parse_allocated(&body).err().unwrap_or_else(|| format!("HTTP {code}")) + &format!(" (HTTP {code})"));
        }
        Err(e) => return Err(e.to_string()),
    };
    parse_allocated(&body)
}

/// Percent-encodes everything but unreserved URL characters.
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encodes_account_tag_and_name() {
        assert_eq!(
            passive_url(" tdhieu94#1319 ", "My Witch"),
            "https://www.pathofexile.com/character-window/get-passive-skills?accountName=tdhieu94%231319&character=My%20Witch&realm=pc"
        );
    }

    #[test]
    fn parses_hashes_and_cluster_hashes() {
        let j = r#"{"hashes":[11,22,33],"hashes_ex":[65536],"mastery_effects":{"1":"2"},"items":[]}"#;
        assert_eq!(parse_allocated(j).unwrap(), HashSet::from([11, 22, 33, 65536]));
    }

    #[test]
    fn private_profile_is_an_error() {
        // A hidden profile answers with an error object, not a tree.
        let e = parse_allocated(r#"{"error":{"code":6,"message":"Forbidden"}}"#).unwrap_err();
        assert!(e.contains("Forbidden"), "{e}");
        assert!(parse_allocated("not json").is_err());
    }
}
