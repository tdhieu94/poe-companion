# Giai đoạn 1: Overlay leveling — Kế hoạch triển khai

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** App Tauri 2 chạy trên Windows: dán mã Path of Building (PoB) → có kế hoạch lấy passive theo thứ tự → mỗi lần lên cấp, overlay hiện 3 node tiếp theo.

**Architecture:** Cargo workspace. Ba crate thuần Rust, test được trên Linux (`poe-log`, `pob`, `passive-tree`), một crate lưu trữ (`plan-store`, SQLite), một app Tauri 2 (`app/`) nối chúng với UI Svelte + TS. Dữ liệu cây passive được chuyển một lần từ `tree.lua` của PoB sang JSON gọn, commit vào repo.

**Tech Stack:** Rust stable (edition 2021), Tauri 2, `tauri-plugin-global-shortcut`, Svelte 5 + TypeScript + Vite, `rusqlite` (feature `bundled`), `flate2`, `base64`, `roxmltree`, `serde`/`serde_json`, `thiserror`; công cụ dev: `mlua` (features `lua54`, `vendored`, `serialize`).

**Spec:** `docs/superpowers/specs/2026-12-14-poe-companion-design.md`

## Global Constraints

- Chỉ POE1 (POE2 làm sau, đừng thêm trừu tượng cho nó). Chỉ Windows cho app chạy thật; các crate lõi phải build và test được trên Linux.
- Không gửi phím/chuột vào game, không đọc bộ nhớ game. Nguồn duy nhất về trạng thái game là `logs/Client.txt`.
- Dòng lên cấp: `: <Tên> (<Class>) is now level <N>`.
- Overlay: trong suốt, không viền, luôn trên, không hiện ở taskbar, chuột bấm xuyên qua khi không ở chế độ tương tác.
- Overlay tự ẩn sau **10 giây**; hiện **3** node tiếp theo.
- Phím tắt toàn cục mặc định `Ctrl+Shift+O` chỉ điều khiển app.
- Dữ liệu cây: repo `PathOfBuildingCommunity/PathOfBuilding`, `src/TreeData/3_30/tree.lua`, commit `55021d35f0c4c60a34a5abc3408966fe219a4174` (bản mới nhất lúc viết kế hoạch; bỏ qua thư mục `*_ruthless`).
- Đường dẫn Client.txt mặc định thử theo thứ tự:
  `C:\Program Files (x86)\Steam\steamapps\common\Path of Exile\logs\Client.txt`,
  `C:\Program Files (x86)\Grinding Gear Games\Path of Exile\logs\Client.txt`. Người dùng sửa được.
- UI tiếng Việt.

## Review Focus

1. **Client.txt bị game xoá/cắt ngắn hoặc chưa tồn tại** (khởi động app trước game): tailer không panic, đọc lại từ đầu khi file ngắn đi, chờ khi file chưa có. → test trong Task 2.
2. **Dòng log bị ghi dở** (không có `\n` cuối) lúc đọc: không mất, không đọc đôi. → test Task 2.
3. **Mã PoB dán có khoảng trắng/xuống dòng, hoặc là link pobb.in / poe.ninja thay vì mã**: khoảng trắng được bỏ; link trả lỗi rõ ràng bằng tiếng Việt. → test Task 3.
4. **Build dùng phiên bản cây khác `3_30`, có node không tồn tại, hoặc có node của cluster jewel (id ≥ 65536)**: kế hoạch vẫn tạo được, node lạ được liệt kê trong `warnings`, không crash. → test Task 5.
5. **Tên nhân vật trong log khác nhân vật gắn kế hoạch** (chơi nhân vật khác): overlay không hiện kế hoạch sai. → test Task 6.

---

## Cấu trúc file

```
Cargo.toml                       # workspace
crates/poe-log/src/{lib.rs,parse.rs,tail.rs}
crates/pob/src/lib.rs
crates/passive-tree/src/{lib.rs,model.rs,plan.rs,svg.rs}
crates/passive-tree/data/tree-3_30.json      # sinh bởi tools/tree-import
crates/plan-store/src/lib.rs
tools/tree-import/src/main.rs    # không phải dependency của app
app/src-tauri/{Cargo.toml,tauri.conf.json,src/main.rs,src/commands.rs,src/watcher.rs,capabilities/default.json}
app/src/{main.ts,App.svelte,overlay.ts,Overlay.svelte,lib/api.ts}
app/{index.html,overlay.html,package.json,vite.config.ts}
.github/workflows/ci.yml
```

---

### Task 1: Workspace + tách dòng log

**Files:**
- Create: `Cargo.toml`, `crates/poe-log/Cargo.toml`, `crates/poe-log/src/lib.rs`, `crates/poe-log/src/parse.rs`, `.gitignore`, `.github/workflows/ci.yml`
- Test: `crates/poe-log/src/parse.rs` (`#[cfg(test)]`)

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
  pub enum LogEvent { LevelUp { character: String, class: String, level: u32 } }
  pub fn parse_line(line: &str) -> Option<LogEvent>;
  ```

- [ ] **Step 1: Test**
  ```rust
  #[test] fn level_up() {
      let l = "2026/12/14 09:00:01 1234567 cffb0719 [INFO Client 9876] : Hieu (Shadow) is now level 12";
      assert_eq!(parse_line(l), Some(LogEvent::LevelUp { character: "Hieu".into(), class: "Shadow".into(), level: 12 }));
  }
  #[test] fn name_with_underscore_and_ascendancy() {
      assert_eq!(parse_line("... [INFO Client 1] : Hieu_Test (Trickster) is now level 40"),
          Some(LogEvent::LevelUp { character: "Hieu_Test".into(), class: "Trickster".into(), level: 40 }));
  }
  #[test] fn chat_spoof_ignored() {   // người khác gõ chat giả dòng lên cấp
      assert_eq!(parse_line("... [INFO Client 1] @From Abc: Hieu (Shadow) is now level 99"), None);
      assert_eq!(parse_line("... [INFO Client 1] #Abc: Hieu (Shadow) is now level 99"), None);
  }
  #[test] fn other_lines_ignored() { assert_eq!(parse_line("... [INFO Client 1] : You have entered Clearfell."), None); }
  #[test] fn crlf_trimmed() { assert!(parse_line("... [INFO Client 1] : A (Shadow) is now level 2\r").is_some()); }
  ```
- [ ] **Step 2:** `cargo test -p poe-log` → FAIL (chưa có `parse_line`).
- [ ] **Step 3: Implement `parse_line`** — tìm `"] : "` đầu tiên sau `[INFO Client`, phần sau phải khớp hoàn toàn `^(\S+) \(([^)]+)\) is now level (\d+)$` (dùng `regex` crate, `OnceLock`). Dòng có `@From`, `@To`, `#`, `$`, `%`, `&` ngay sau `] ` là chat → `None`.
- [ ] **Step 4:** `cargo test -p poe-log` → PASS.
- [ ] **Step 5: CI** — `ci.yml`: job `core` trên `ubuntu-latest` chạy `cargo test --workspace --exclude app`; job `app` trên `windows-latest` chạy `npm ci && npm run tauri build` trong `app/` (thêm ở Task 7, tạm thời chỉ job `core`).
- [ ] **Step 6: Commit** `feat(poe-log): parse level-up lines`

### Task 2: Theo dõi Client.txt

**Files:** Create `crates/poe-log/src/tail.rs`; Test cùng file.

**Interfaces:**
- Consumes: `parse_line` (Task 1)
- Produces:
  ```rust
  pub struct LogTailer { /* path, offset: u64, partial: String */ }
  impl LogTailer {
      pub fn new(path: impl Into<PathBuf>) -> Self;          // bắt đầu ở CUỐI file nếu file đã tồn tại
      pub fn poll(&mut self) -> std::io::Result<Vec<LogEvent>>; // file chưa có → Ok(vec![])
  }
  ```

- [ ] **Step 1: Tests** (dùng `tempfile`)
  - `starts_at_end`: file có sẵn 1 dòng lên cấp → `new` + `poll` trả `[]`; append thêm 1 dòng → `poll` trả 1 event.
  - `partial_line_buffered`: append `"... : A (Shadow) is now lev"` → `[]`; append `"el 3\n"` → 1 event level 3; poll tiếp → `[]`.
  - `truncation_resets`: sau khi đọc, ghi đè file bằng nội dung ngắn hơn chứa 1 dòng lên cấp → poll trả đúng 1 event.
  - `missing_file_ok`: path không tồn tại → `poll` = `Ok([])`; tạo file + 1 dòng → poll kế trả 1 event (file mới tạo sau `new` thì đọc từ đầu).
  - `non_utf8_bytes_tolerated`: byte `0xFF` trong dòng không liên quan → không lỗi.
- [ ] **Step 2:** chạy → FAIL.
- [ ] **Step 3: Implement** — mở file mỗi lần `poll` (Windows: `share_mode` đọc chung, mặc định của `File::open` là đủ), `metadata.len() < offset` → offset = 0; đọc từ offset, `String::from_utf8_lossy`, tách theo `\n`, phần cuối không có `\n` giữ trong `partial`.
- [ ] **Step 4:** PASS. **Step 5: Commit** `feat(poe-log): tail Client.txt`

### Task 3: Giải mã mã PoB

**Files:** Create `crates/pob/{Cargo.toml,src/lib.rs}`, `crates/pob/tests/fixtures/sample.xml`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, serde::Serialize)]
  pub struct PobBuild { pub class_name: String, pub ascendancy: Option<String>, pub level: u32, pub specs: Vec<TreeSpec> }
  #[derive(Debug, Clone, serde::Serialize)]
  pub struct TreeSpec { pub title: String, pub tree_version: String, pub nodes: Vec<u32>, pub mastery_effects: Vec<(u32, u32)> } // (mastery node id, effect id)
  #[derive(Debug, thiserror::Error)]
  pub enum PobError { #[error("Đây là đường link, hãy mở link và bấm Export để lấy mã")] IsLink,
                      #[error("Mã PoB không hợp lệ")] InvalidCode, #[error("Không đọc được build: {0}")] Xml(String) }
  pub fn decode_build_code(code: &str) -> Result<PobBuild, PobError>;
  pub fn encode_xml_for_test(xml: &str) -> String; // zlib + base64 URL-safe, chỉ dùng trong test
  ```

- [ ] **Step 1: Fixture + tests.** `sample.xml`:
  ```xml
  <PathOfBuilding><Build level="68" className="Shadow" ascendClassName="Trickster"/>
  <Tree activeSpec="2"><Spec title="Lv 30" treeVersion="3_30" nodes="44683,45272"/>
  <Spec title="Cuối" treeVersion="3_30" nodes="44683,45272,58229,10118" masteryEffects="{10118,19002}"/></Tree></PathOfBuilding>
  ```
  Tests: `roundtrip` (encode → decode: class "Shadow", ascendancy Some("Trickster"), level 68, 2 specs, specs[1].nodes == [44683,45272,58229,10118], specs[1].mastery_effects == [(10118,19002)]); `whitespace_and_newlines_stripped`; `standard_base64_also_accepted` (`+`/`/`); `link_rejected` (`"https://pobb.in/abc"` → `IsLink`); `garbage_rejected` → `InvalidCode`; `ascendancy_none` khi `ascendClassName="None"` hoặc thiếu. Thêm `real_code` `#[ignore]` đọc `tests/fixtures/real.txt` nếu có (Hieu cung cấp mã thật).
- [ ] **Step 2:** FAIL. **Step 3: Implement** — bỏ mọi whitespace; `http`/`www.` ở đầu → `IsLink`; `-`→`+`, `_`→`/`, decode base64 (cho phép thiếu padding); `ZlibDecoder`, lỗi thì thử `DeflateDecoder`; parse bằng `roxmltree`. Trùng node trong `nodes` bị gộp.
- [ ] **Step 4:** PASS. **Step 5: Commit** `feat(pob): decode PoB export codes`

### Task 4: Dữ liệu cây passive

**Files:** Create `tools/tree-import/{Cargo.toml,src/main.rs}`, `crates/passive-tree/{Cargo.toml,src/lib.rs,src/model.rs}`, `crates/passive-tree/data/tree-3_30.json`, `crates/passive-tree/tests/fixtures/mini.json`

**Interfaces:**
- Produces (JSON và struct dùng chung, `serde`):
  ```rust
  pub struct Node { pub id: u32, pub name: String, pub kind: NodeKind, pub ascendancy: Option<String>, pub group: u32,
                    pub x: f32, pub y: f32, pub stats: Vec<String>, pub neighbors: Vec<u32>,
                    pub mastery_effects: Vec<MasteryEffect> }   // chỉ có ở node Mastery
  pub struct MasteryEffect { pub id: u32, pub stats: Vec<String> }
  pub enum NodeKind { Small, Notable, Keystone, JewelSocket, Mastery, ClassStart, AscendancyStart }
  pub struct PassiveTree { pub version: String, pub nodes: HashMap<u32, Node>, pub class_starts: HashMap<String, u32> }
  impl PassiveTree {
      pub fn from_json(s: &str) -> Result<Self, serde_json::Error>;
      pub fn bundled() -> &'static PassiveTree;   // include_str!("../data/tree-3_30.json"), OnceLock
  }
  ```

- [ ] **Step 1: Importer.** `cargo run -p tree-import -- <đường dẫn tree.lua> <out.json>`: dùng `mlua` chạy file Lua (nó `return {...}`), lấy `nodes`, `groups`, `classes`, `constants.orbitRadii`, `constants.skillsPerOrbit`. Bỏ node không có `group` (trừ khi là mastery — mastery cũng có `group`), bỏ node `isProxy`/không có tên. Toạ độ (giống PoB `PassiveTree:CalcOrbitAngles`):
  ```
  n = skillsPerOrbit[orbit+1]
  deg = n==16 ? [0,30,45,60,90,120,135,150,180,210,225,240,270,300,315,330][orbitIndex]
      : n==40 ? [0,10,20,30,40,45,50,60,70,80,90,100,110,120,130,135,140,150,160,170,180,
                 190,200,210,220,225,230,240,250,260,270,280,290,300,310,315,320,330,340,350][orbitIndex]
      : 360*orbitIndex/n
  r = orbitRadii[orbit+1];  x = group.x + r*sin(rad(deg));  y = group.y - r*cos(rad(deg))
  ```
  `neighbors` = `out` ∪ `in` (chuỗi → u32), bỏ cạnh tới node không tồn tại, bỏ cạnh giữa node thường và node có `ascendancyName` (đường nối class start ↔ ascendancy chỉ là hình vẽ). `classStartIndex = k` → `kind=ClassStart`, `class_starts[classes[k+1].name] = id` (ví dụ 44683 → "Shadow"). `isAscendancyStart` → `AscendancyStart`; `isMastery` → `Mastery` kèm `masteryEffects[].{effect,stats}`; `isNotable`/`isKeystone`/`isJewelSocket` theo tên. `version` = `"3_30@55021d35"`.
- [ ] **Step 2: Tests** (`mini.json` viết tay 7 node, có 1 mastery): `loads_mini`; `bundled_has_shadow_start` (`class_starts["Shadow"] == 44683`, neighbors chứa 45272, 58229, 55236, 18635); `bundled_has_all_seven_classes`; `edges_are_symmetric` trên bundled; `mastery_has_effects` (node 10118 kind Mastery, có effect 19002); `bundled_counts` (số notable > 500).
- [ ] **Step 3:** chạy importer, commit JSON (mục tiêu < 3 MB; bỏ trường không dùng nếu lớn hơn).
- [ ] **Step 4:** `cargo test -p passive-tree` PASS. **Step 5: Commit** `feat(passive-tree): bundled POE1 3.30 tree data`

### Task 5: Lập kế hoạch lấy điểm

**Files:** Create `crates/passive-tree/src/plan.rs`; Test cùng file + `tests/plan_bundled.rs`

**Interfaces:**
- Consumes: `PassiveTree`, `Node` (Task 4); `PobBuild`, `TreeSpec` (Task 3)
- Produces:
  ```rust
  #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
  pub struct PlanStep { pub node_id: u32, pub name: String, pub kind: NodeKind, pub checkpoint: String }
  #[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
  pub struct Plan { pub class_name: String, pub steps: Vec<PlanStep>, pub ascendancy_steps: Vec<PlanStep>, pub warnings: Vec<String> }
  pub fn build_plan(tree: &PassiveTree, build: &PobBuild) -> Plan;
  ```

- [ ] **Step 1: Tests trên `mini.json`** (vẽ cây nhỏ trong comment test):
  - `follows_specs_in_order`: spec A ⊂ spec B → mọi node của A đứng trước node chỉ có ở B; checkpoint đúng title.
  - `each_step_connected`: mỗi bước kề với start hoặc một bước trước nó.
  - `nearest_notable_first`: hai notable cách start 2 và 4 bước → các node đường tới notable gần được lấy trước.
  - `ascendancy_separate`: node có `ascendancy` vào `ascendancy_steps`, không vào `steps`.
  - `unknown_nodes_warned`: node id 999999 → không trong steps, `warnings` có 1 dòng nhắc id đó; node id 70000 → warning "cluster jewel chưa hỗ trợ"; spec `tree_version="3_25"` → warning về phiên bản.
  - `unreachable_node_warned`: node tồn tại nhưng không nối được với tập đã chọn → warning, không lặp vô hạn.
  - `class_start_excluded`: node start không nằm trong steps.
  - `mastery_after_group_node`: mastery cùng group với node bước 2 → nằm ở bước 3, tên chứa stat của effect đã chọn.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3: Implement** — thuật toán:
  ```
  allocated = {class_starts[build.class_name]}
  for spec in build.specs (theo thứ tự):
      targets = spec.nodes (bỏ ascendancy, bỏ start, bỏ node lạ → warning) \ allocated
      loop while targets không rỗng:
          BFS nhiều nguồn từ allocated, chỉ đi qua node thuộc targets
          ưu tiên: notable/keystone/jewel gần nhất; nếu không còn, node thường gần nhất; hoà thì id nhỏ hơn
          thêm cả đường đi (theo thứ tự từ allocated ra) vào steps với checkpoint = spec.title
          nếu BFS không tới được target nào còn lại → warning cho từng node, break
  ascendancy_steps: cùng cách, bắt đầu từ node AscendancyStart của ascendancy đó
  ```
  Chỉ đi qua node trong `targets ∪ allocated` để không tự thêm node ngoài build.
  Mastery: không nằm trên đường đi. Mastery có trong spec được chèn ngay sau bước đầu tiên lấy một node cùng `group`; `PlanStep.name` = `"<tên mastery>: <stats của effect đã chọn>"` lấy từ `mastery_effects` của spec (không có lựa chọn → chỉ tên). Node id ≥ 65536 (cluster jewel) → bỏ, warning "cluster jewel chưa hỗ trợ".
- [ ] **Step 4:** PASS. **Step 5:** `tests/plan_bundled.rs`: build Shadow tối thiểu dùng id thật quanh 44683 (44683 → 45272, 58229, 55236, 18635) → plan không rỗng, không warning. **Step 6: Commit** `feat(passive-tree): leveling plan from PoB specs`

### Task 6: Lưu kế hoạch + ảnh cây thu nhỏ

**Files:** Create `crates/plan-store/{Cargo.toml,src/lib.rs}`, `crates/passive-tree/src/svg.rs`

**Interfaces:**
- Consumes: `Plan`, `PlanStep` (Task 5)
- Produces:
  ```rust
  pub struct PlanStore { conn: rusqlite::Connection }
  #[derive(serde::Serialize)] pub struct StoredPlan { pub id: i64, pub character: Option<String>, pub title: String, pub plan: Plan, pub done: Vec<bool> }
  impl PlanStore {
      pub fn open(path: &Path) -> rusqlite::Result<Self>;   // tạo bảng nếu chưa có; ":memory:" cho test
      pub fn save(&self, title: &str, character: Option<&str>, plan: &Plan) -> rusqlite::Result<i64>; // plan mới thành active
      pub fn active_for(&self, character: &str) -> rusqlite::Result<Option<StoredPlan>>;
      pub fn active_any(&self) -> rusqlite::Result<Option<StoredPlan>>;
      pub fn set_done(&self, plan_id: i64, step_index: usize, done: bool) -> rusqlite::Result<()>;
      pub fn next_steps(&self, plan_id: i64, n: usize) -> rusqlite::Result<Vec<(usize, PlanStep)>>;
      pub fn points_to_next_notable(&self, plan_id: i64) -> rusqlite::Result<Option<(String, usize)>>;
  }
  // svg.rs
  pub fn render_svg(tree: &PassiveTree, plan: &Plan, done: &[bool], highlight: &[u32], size_px: u32) -> String;
  ```
- [ ] **Step 1: Tests:**
  - `save_and_load_roundtrip`, `set_done_persists` (mở lại DB file tạm vẫn còn).
  - `next_steps_skips_done`: done[0..2]=true → `next_steps(id,3)` trả index 2,3,4.
  - `character_binding`: plan gắn "Hieu" → `active_for("Khac")` = None; plan `character=None` → `active_any` trả nó và `active_for("Khac")` cũng None (overlay dùng `active_for` trước, rồi plan không gắn tên).
  - `points_to_next_notable`: steps [Small, Small, Notable "Heart"] chưa làm → `Some(("Heart", 3))`.
  - `svg_contains_highlight`: SVG chứa `data-id="<id>"` cho node highlight, có class `next`; viewBox ôm các node đã làm + highlight với lề 300 đơn vị.
- [ ] **Step 2:** FAIL. **Step 3: Implement** — bảng `plans(id, title, character, plan_json, created_at, active)`, `plan_done(plan_id, idx, done)`. `save` đặt các plan khác cùng `character` thành `active=0`. **Step 4:** PASS. **Step 5: Commit** `feat: plan store and tree thumbnail`

### Task 7: Vỏ app Tauri + watcher

**Files:** Create `app/` (theo `npm create tauri-app@latest`, template Svelte + TS), `app/src-tauri/src/{main.rs,commands.rs,watcher.rs}`, `capabilities/default.json`; Modify `.github/workflows/ci.yml` (job `app`).

**Interfaces:**
- Consumes: `LogTailer`, `LogEvent` (Task 1–2); `decode_build_code` (Task 3); `PassiveTree::bundled`, `build_plan`, `render_svg` (Task 4–6); `PlanStore` (Task 6)
- Produces — Tauri commands (tên dùng trong `app/src/lib/api.ts`):
  ```rust
  #[tauri::command] fn import_build(code: String, title: String, character: Option<String>) -> Result<StoredPlan, String>;
  #[tauri::command] fn get_active_plan() -> Result<Option<StoredPlan>, String>;
  #[tauri::command] fn set_step_done(plan_id: i64, index: usize, done: bool) -> Result<(), String>;
  #[tauri::command] fn tree_svg(plan_id: i64) -> Result<String, String>;
  #[tauri::command] fn get_settings() -> Settings;  fn set_settings(s: Settings) -> Result<(), String>;
  #[derive(Serialize, Deserialize, Clone)] struct Settings { client_txt: Option<String>, overlay_x: i32, overlay_y: i32, hotkey: String }
  ```
  Event gửi tới cửa sổ `overlay`: `"level-up"` với payload
  `{ character: String, level: u32, steps: Vec<(usize, PlanStep)>, next_notable: Option<(String, usize)>, plan_id: i64 }`.
- [ ] **Step 1:** `tauri.conf.json`: cửa sổ `main` (900×700) và `overlay` (`url: "overlay.html"`, 360×220, `transparent: true`, `decorations: false`, `alwaysOnTop: true`, `skipTaskbar: true`, `visible: false`, `shadow: false`, `focus: false`). Khi tạo overlay gọi `set_ignore_cursor_events(true)`.
- [ ] **Step 2: watcher.rs** — thread riêng, `poll` mỗi 500 ms. `LevelUp` → `active_for(character)` rồi `active_any()` (chỉ khi plan đó `character = None`); có plan → emit `"level-up"` và `overlay.show()`; không có → bỏ qua. Settings `client_txt=None` → thử hai đường dẫn mặc định (Global Constraints). Đổi đường dẫn trong settings → tạo lại `LogTailer`.
- [ ] **Step 3: Test** `watcher::select_plan(store, character) -> Option<StoredPlan>` tách ra hàm thuần, test 3 trường hợp Review Focus #5 bằng `PlanStore::open(":memory:")`.
- [ ] **Step 4: Phím tắt** `tauri-plugin-global-shortcut`: `Ctrl+Shift+O` bật/tắt chế độ tương tác: hiện overlay, `set_ignore_cursor_events(false)`, emit `"overlay-interactive"` `true`; nhấn lại → ẩn, `true` cho ignore.
- [ ] **Step 5:** DB và settings ở `app_data_dir()` (`plans.sqlite`, `settings.json`).
- [ ] **Step 6:** CI job `app` trên `windows-latest` build ra `.msi`, upload artifact. Chạy `cargo test --workspace --exclude app` vẫn PASS.
- [ ] **Step 7: Commit** `feat(app): tauri shell, log watcher, overlay window`

### Task 8: Giao diện chính + overlay

**Files:** Create `app/src/App.svelte`, `app/src/Overlay.svelte`, `app/src/overlay.ts`, `app/src/lib/api.ts`, `app/overlay.html`

**Interfaces:**
- Consumes: commands và events của Task 7.

- [ ] **Step 1: Cửa sổ chính** (tiếng Việt):
  - Ô "Đường dẫn Client.txt" (hiện đường dẫn đang dùng, trạng thái "Đã tìm thấy"/"Không thấy file").
  - Ô dán mã PoB, ô "Tên kế hoạch", ô "Tên nhân vật (để trống = mọi nhân vật)", nút "Tạo kế hoạch". Lỗi từ `PobError` hiện nguyên văn.
  - Danh sách bước: số thứ tự, tên node (notable in đậm, keystone màu khác), checkpoint, checkbox "Đã lấy". Các `warnings` hiện trong khung vàng ở đầu.
  - Ảnh cây thu nhỏ từ `tree_svg`.
- [ ] **Step 2: Overlay**: nền đen mờ 75%, chữ trắng 14px. Nội dung:
  ```
  Lv 42 → Nên lấy tiếp:
   1. <tên node> (+ dòng stat đầu tiên)
   2. …
   3. …
  Còn N điểm tới <notable>
  ```
  Tự ẩn sau 10 giây (gọi `getCurrentWindow().hide()`); một sự kiện `level-up` mới khởi động lại bộ đếm. Ở chế độ tương tác: mỗi dòng có nút ✓ gọi `set_step_done`, hiện thêm ảnh cây, không tự ẩn.
- [ ] **Step 3: Kiểm tra trên Linux bằng `npm run build`** (type-check, không lỗi). **Step 4: Commit** `feat(ui): main window and overlay`

### Task 9: Thử thật trên Windows (Hieu)

- [ ] **Step 1:** Tải `.msi` từ artifact CI, cài.
- [ ] **Step 2:** Mở app, kiểm tra trạng thái "Đã tìm thấy" Client.txt; dán mã PoB build đang chơi.
- [ ] **Step 3:** Chạy POE1 ở Windowed Fullscreen, tạo nhân vật mới hoặc chơi tiếp tới lần lên cấp kế: overlay hiện ≤ 1 giây sau khi lên cấp, tự ẩn sau 10 giây, không chặn chuột trong game.
- [ ] **Step 4:** `Ctrl+Shift+O`: đánh dấu được node, nhấn lại thì overlay ẩn và game nhận chuột bình thường.
- [ ] **Step 5:** Gửi lại 20 dòng cuối `Client.txt` (để thêm vào fixture) và mã PoB (vào `crates/pob/tests/fixtures/real.txt`) nếu có lỗi.
