//! Picking a build on poe.ninja inside the app's own "ninja" window.
//!
//! The window gets a gold "Dùng build này" button. It copies the PoB code
//! poe.ninja shows on the character page ("Import code for Path of
//! Building") to the clipboard, as the player could with poe.ninja's own
//! copy button. The clipboard watcher sees the code
//! and, when the ninja window is in front, makes it the build of the
//! character the window was opened for. Only the one build the player picked
//! is read; nothing is downloaded from poe.ninja in bulk.
use crate::AppState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

/// Runs in every page of the ninja window.
pub const NINJA_JS: &str = r#"
(function () {
  if (window.__pcInit) return;
  window.__pcInit = true;
  function toast(msg) {
    var t = document.getElementById('pc-toast');
    if (!t) {
      t = document.createElement('div');
      t.id = 'pc-toast';
      t.style.cssText = 'position:fixed;right:20px;bottom:80px;z-index:2147483647;max-width:360px;padding:10px 14px;border-radius:8px;background:#1d1a14;color:#f1e6c8;border:1px solid #c8a35a;font:14px system-ui,sans-serif;box-shadow:0 4px 18px rgba(0,0,0,.5)';
      document.body.appendChild(t);
    }
    t.textContent = msg;
    t.style.display = 'block';
    clearTimeout(window.__pcToastTimer);
    window.__pcToastTimer = setTimeout(function () { t.style.display = 'none'; }, 6000);
  }
  window.__pcToast = toast;
  var CODE = /^[A-Za-z0-9_+\/=-]{200,}$/;
  // The PoB code poe.ninja shows on a character page ("Import code for
  // Path of Building" box): an input's value, or a text element.
  function pobCode() {
    var fields = document.querySelectorAll('input, textarea');
    for (var i = 0; i < fields.length; i++) {
      var v = (fields[i].value || '').trim();
      if (CODE.test(v)) return v;
    }
    var els = document.querySelectorAll('body *');
    for (var j = 0; j < els.length; j++) {
      if (els[j].children.length) continue;
      var t = (els[j].textContent || '').trim();
      if (CODE.test(t)) return t;
    }
    return null;
  }
  function copyText(text) {
    function fallback() {
      var ta = document.createElement('textarea');
      ta.value = text;
      ta.style.cssText = 'position:fixed;left:-9999px;top:0';
      document.body.appendChild(ta);
      ta.select();
      var ok = false;
      try { ok = document.execCommand('copy'); } catch (e) {}
      ta.remove();
      return ok;
    }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      return navigator.clipboard.writeText(text).then(function () { return true; }, fallback);
    }
    return Promise.resolve(fallback());
  }
  function ensure() {
    if (!document.body) return;
    var b = document.getElementById('pc-use');
    if (!b) {
      b = document.createElement('button');
      b.id = 'pc-use';
      b.textContent = '⚔ Dùng build này cho tool';
      b.style.cssText = 'position:fixed;right:20px;bottom:20px;z-index:2147483647;padding:12px 18px;border-radius:8px;border:0;background:#c8a35a;color:#1a1408;font:700 15px system-ui,sans-serif;cursor:pointer;box-shadow:0 4px 18px rgba(0,0,0,.5)';
      b.onclick = function () {
        var code = pobCode();
        if (!code) { toast('Bấm vào một nhân vật trong danh sách trước, rồi bấm nút này.'); return; }
        toast('Đang lấy build…');
        copyText(code).then(function (ok) {
          if (!ok) toast('Không chép được mã PoB. Bấm nút chép cạnh ô "Import code" của poe.ninja cũng được.');
        });
      };
      document.body.appendChild(b);
    }
    b.style.display = /\/character\//.test(location.pathname) ? 'block' : 'none';
  }
  setInterval(ensure, 700);
  document.addEventListener('DOMContentLoaded', ensure);
})();
"#;

/// True for text that is a Path of Building export code.
pub fn looks_like_pob(text: &str) -> bool {
    let t = text.trim();
    t.len() > 100
        && !t.contains(char::is_whitespace)
        && t.chars().all(|c| c.is_ascii_alphanumeric() || "-_+/=".contains(c))
        && pob::decode_build_code(t).is_ok()
}

#[derive(Clone, Serialize)]
pub struct PobCopied {
    pub code: String,
}

fn toast(app: &AppHandle, msg: &str) {
    if let Some(w) = app.get_webview_window("ninja") {
        let _ = w.eval(format!("window.__pcToast && window.__pcToast({})", serde_json::to_string(msg).unwrap_or_default()));
    }
}

/// A PoB code was copied. From the ninja window: use it for that window's
/// character right away. From anywhere else: ask in the main window.
pub fn on_pob_copied(app: &AppHandle, code: &str) {
    let state = app.state::<AppState>();
    let from_ninja = app.get_webview_window("ninja").and_then(|w| w.is_focused().ok()).unwrap_or(false);
    let character = state.ninja_for.lock().unwrap().clone();
    match (from_ninja, character) {
        (true, Some(c)) => match crate::commands::add_build(&state, code, Some(&c)) {
            Ok(entry) => {
                toast(app, &format!("Xong! Đã chọn build {} cho {c}. Quay lại tool để xem hướng dẫn.", entry.name));
                let _ = app.emit("build-chosen", c);
            }
            Err(e) => toast(app, &format!("Không dùng được build này: {e}")),
        },
        _ => {
            let _ = app.emit("pob-copied", PobCopied { code: code.trim().to_string() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<PathOfBuilding><Build level="90" className="Witch" ascendClassName="Elementalist"/><Tree activeSpec="1"><Spec title="End" treeVersion="3_30" classId="3" ascendClassId="2" nodes="1,2,3"/></Tree></PathOfBuilding>"#;

    #[test]
    fn pob_codes_are_recognised() {
        let code = pob::encode_xml_for_test(XML);
        assert!(looks_like_pob(&code), "{code}");
        assert!(looks_like_pob(&format!("\n{code}  ")));
    }

    #[test]
    fn other_clipboard_text_is_not_a_pob_code() {
        assert!(!looks_like_pob("Item Class: Boots\nRarity: Rare\nGale Track"));
        assert!(!looks_like_pob("https://poe.ninja/poe1/pob/abc"));
        assert!(!looks_like_pob(&"A".repeat(300)));
    }
}
