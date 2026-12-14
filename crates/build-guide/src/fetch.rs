//! Downloads PoB codes from the paste sites guides link to.
//! URL patterns come from PoB's own `src/Modules/BuildSiteTools.lua`.

#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("Link này chưa được hỗ trợ")]
    Unsupported,
    #[error("Không tải được build: {0}")]
    Network(String),
    #[error("Trang trả về không phải mã PoB")]
    NotACode,
}

/// Where to download the raw code for a build link; `None` = unsupported site.
pub fn download_url(link: &str) -> Option<String> {
    let link = link.trim();
    let link = link.split(['?', '#']).next()?.trim_end_matches('/');
    let rest = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://")).unwrap_or(link);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let id_after = |prefix: &str| -> Option<&str> {
        let id = rest.strip_prefix(prefix)?;
        (!id.is_empty() && !id.contains('/')).then_some(id)
    };
    if let Some(id) = id_after("pobb.in/") {
        return Some(format!("https://pobb.in/pob/{id}"));
    }
    if let Some(id) = id_after("pob.codes/b/") {
        return Some(format!("https://api.pob.codes/{id}/raw"));
    }
    if let Some(id) = id_after("poe.ninja/poe1/pob/").or_else(|| id_after("poe.ninja/pob/")) {
        return Some(format!("https://poe.ninja/poe1/pob/raw/{id}"));
    }
    if let Some(id) = id_after("pastebin.com/") {
        return Some(format!("https://pastebin.com/raw/{id}"));
    }
    None
}

/// Checks a downloaded body is a PoB code and returns it trimmed.
pub fn validate_code(body: &str) -> Result<String, FetchError> {
    let code = body.trim();
    if code.is_empty() || code.contains('<') {
        return Err(FetchError::NotACode);
    }
    pob::decode_build_code(code).map_err(|_| FetchError::NotACode)?;
    Ok(code.to_string())
}

/// What the user pasted to add a build: a supported PoB link, or a PoB code itself.
#[derive(Debug, Clone, PartialEq)]
pub enum BuildInput {
    Link(String),
    /// `key` is a stable id for the code ("code:<hash>"), used as its cache url.
    Code { key: String, code: String },
}

pub fn parse_build_input(s: &str) -> Result<BuildInput, FetchError> {
    let s = s.trim();
    if download_url(s).is_some() {
        return Ok(BuildInput::Link(s.to_string()));
    }
    let code = validate_code(s).map_err(|_| FetchError::Unsupported)?;
    // FNV-1a: stable across builds, unlike std's hasher.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in code.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    Ok(BuildInput::Code { key: format!("code:{h:016x}"), code })
}

pub fn fetch_code(link: &str) -> Result<String, FetchError> {
    let url = download_url(link).ok_or(FetchError::Unsupported)?;
    let body = ureq::get(&url)
        .set("User-Agent", "poe-companion/0.1 (personal tool)")
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(|e| FetchError::Network(e.to_string()))?
        .into_string()
        .map_err(|e| FetchError::Network(e.to_string()))?;
    validate_code(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_pobbin() {
        assert_eq!(download_url("https://pobb.in/AbC_12-x").as_deref(), Some("https://pobb.in/pob/AbC_12-x"));
        assert_eq!(download_url("pobb.in/AbC").as_deref(), Some("https://pobb.in/pob/AbC"));
    }

    #[test]
    fn maps_pobcodes() {
        assert_eq!(download_url("https://pob.codes/b/xyz").as_deref(), Some("https://api.pob.codes/xyz/raw"));
    }

    #[test]
    fn maps_poeninja_both_forms() {
        assert_eq!(download_url("https://poe.ninja/pob/abc").as_deref(), Some("https://poe.ninja/poe1/pob/raw/abc"));
        assert_eq!(download_url("https://poe.ninja/poe1/pob/abc").as_deref(), Some("https://poe.ninja/poe1/pob/raw/abc"));
    }

    #[test]
    fn maps_pastebin() {
        assert_eq!(download_url("https://pastebin.com/Qw3rTy").as_deref(), Some("https://pastebin.com/raw/Qw3rTy"));
    }

    #[test]
    fn unsupported_site() {
        assert_eq!(download_url("https://maxroll.gg/poe/build-guides/x"), None);
        assert_eq!(download_url("hello"), None);
        assert_eq!(download_url("https://pobb.in/"), None);
    }

    #[test]
    fn strips_query_and_trailing_slash() {
        assert_eq!(download_url("  https://pobb.in/AbC/?ref=x#top ").as_deref(), Some("https://pobb.in/pob/AbC"));
    }

    #[test]
    fn html_body_is_not_a_code() {
        assert!(matches!(validate_code("<!doctype html><html>404</html>"), Err(FetchError::NotACode)));
        assert!(matches!(validate_code("   "), Err(FetchError::NotACode)));
        assert!(matches!(validate_code("zzzz"), Err(FetchError::NotACode)));
    }

    #[test]
    fn valid_code_passes() {
        let xml = r#"<PathOfBuilding><Build level="1" className="Witch"/><Tree><Spec treeVersion="3_30" nodes="1"/></Tree></PathOfBuilding>"#;
        let code = pob::encode_xml_for_test(xml);
        assert_eq!(validate_code(&format!("\n{code}\n")).unwrap(), code);
    }

    #[test]
    fn input_link_or_code() {
        let xml = r#"<PathOfBuilding><Build level="1" className="Witch"/><Tree><Spec treeVersion="3_30" nodes="1"/></Tree></PathOfBuilding>"#;
        let code = pob::encode_xml_for_test(xml);
        assert_eq!(parse_build_input(" https://poe.ninja/poe1/pob/9d6ff ").unwrap(), BuildInput::Link("https://poe.ninja/poe1/pob/9d6ff".into()));
        let BuildInput::Code { key, code: c } = parse_build_input(&format!("{code}\n")).unwrap() else { panic!() };
        assert_eq!(c, code);
        assert!(key.starts_with("code:"));
        assert_eq!(parse_build_input(&code).unwrap(), parse_build_input(&code).unwrap());
        assert!(matches!(parse_build_input("https://example.com/x"), Err(FetchError::Unsupported)));
        assert!(matches!(parse_build_input("hello"), Err(FetchError::Unsupported)));
    }

    #[test]
    #[ignore]
    fn live_fetch() {
        let link = std::env::var("POB_LINK").expect("set POB_LINK");
        fetch_code(&link).unwrap();
    }
}
