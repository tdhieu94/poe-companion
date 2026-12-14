# Giai đoạn 2: Thư viện build — Kế hoạch triển khai

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Hieu chọn build từ thư viện có sẵn (không dán PoB); app gợi ý passive, gem, trang bị (dòng core/hỗ trợ) và jewel theo cấp nhân vật đọc từ log.

**Architecture:** Mở rộng crate `pob` để đọc item/gem/jewel; crate mới `build-guide` (catalog, tải PoB từ link, dữ liệu gem, phân loại dòng, chọn mốc theo cấp, ghép thành `BuildGuide`); `plan-store` lưu build đã chọn cho từng nhân vật và cache mã PoB; app Tauri thêm lệnh + UI chọn build và trang chi tiết; overlay nhắc gem khi sang mốc.

**Tech Stack:** như giai đoạn 1 + `ureq` 2 (blocking HTTP, rustls) cho tải PoB.

**Spec:** `docs/superpowers/specs/2026-12-14-build-library-design.md` (và spec tổng `2026-12-14-poe-companion-design.md`).

## Global Constraints

- POE1 patch 3.30. Catalog `crates/build-guide/catalog/3_30.json`.
- Không gửi input vào game, không đọc bộ nhớ game. HTTP chỉ tới các site PoB ở bảng dưới, User-Agent `poe-companion/0.1 (personal tool)`.
- Bảng tải (lấy từ PoB `BuildSiteTools.lua`):
  `pobb.in/<id>` → `https://pobb.in/pob/<id>`; `pob.codes/b/<id>` → `https://api.pob.codes/<id>/raw`;
  `poe.ninja/pob/<id>` hoặc `poe.ninja/poe1/pob/<id>` → `https://poe.ninja/poe1/pob/raw/<id>`; `pastebin.com/<id>` → `https://pastebin.com/raw/<id>`.
- Kiểu chơi: `LeagueStarter`, `Budget`, `Endgame`. Phòng thủ: `Life`, `EnergyShield`, `Hybrid`, `Ward`.
- UI tiếng Việt; phân loại dòng luôn ghi "gợi ý tự động".

## Review Focus

1. **Link PoB hỏng/404/hết mạng hoặc trả về HTML thay vì mã:** lỗi tiếng Việt rõ, không crash, cache cũ vẫn dùng được. → test Task 3.
2. **Build không có ItemSet/SkillSet nhiều mốc** (chỉ một bộ) hoặc tiêu đề mốc không khớp `title_match`: vẫn có ít nhất 1 mốc phủ cấp 1–100. → test Task 5.
3. **Item text lạ** (dòng `{crafted}`, `{fractured}`, `{range:0.5}`, `Implicits: 0`, unique không có base dòng riêng, item magic): không mất dòng, không panic. → test Task 1.
4. **Nhân vật đổi build giữa chừng hoặc chưa chọn build:** overlay không hiện gợi ý của build khác. → test Task 6.
5. **Cấp vượt mọi mốc hoặc mốc chồng nhau:** chọn mốc có `from_level` lớn nhất ≤ cấp. → test Task 5.

---

## Cấu trúc file

```
crates/pob/src/{lib.rs, items.rs, skills.rs}
crates/build-guide/src/{lib.rs, catalog.rs, fetch.rs, gems.rs, classify.rs, stages.rs, guide.rs}
crates/build-guide/catalog/3_30.json
crates/build-guide/data/gems-3_30.json        # sinh bởi tools/gem-import
tools/gem-import/src/main.rs
crates/plan-store/src/lib.rs                   # thêm bảng character_builds, pob_cache, characters
app/src-tauri/src/{commands.rs, watcher.rs, lib.rs}
app/src/{App.svelte, Overlay.svelte, lib/api.ts, BuildPicker.svelte, BuildDetail.svelte}
```

---

### Task 1: PoB — item, gem, jewel

**Files:** Modify `crates/pob/src/lib.rs`; Create `crates/pob/src/items.rs`, `crates/pob/src/skills.rs`, `crates/pob/tests/fixtures/full.xml`

**Interfaces — Produces** (thêm vào `PobBuild`, mọi trường `Serialize`):
```rust
pub struct PobBuild { /* giữ nguyên */ pub items: Vec<Item>, pub item_sets: Vec<ItemSet>, pub skill_sets: Vec<SkillSet>,
                      pub jewel_sockets: Vec<(u32, u32)> /* (node id, item id) của spec active */ }
pub enum Rarity { Normal, Magic, Rare, Unique, Relic }
pub struct Item { pub id: u32, pub rarity: Rarity, pub name: String, pub base: String, pub level_req: Option<u32>,
                  pub implicits: Vec<Mod>, pub explicits: Vec<Mod> }
pub struct Mod { pub text: String, pub crafted: bool, pub fractured: bool }
pub struct ItemSet { pub title: String, pub slots: Vec<(String, u32)> /* (slot name, item id), bỏ itemId 0 */ }
pub struct SkillSet { pub title: String, pub groups: Vec<SkillGroup> }
pub struct SkillGroup { pub slot: Option<String>, pub label: Option<String>, pub enabled: bool, pub gems: Vec<Gem>, pub main_active: usize }
pub struct Gem { pub name: String, pub level: u32, pub quality: u32, pub enabled: bool }
pub fn parse_item_text(id: u32, text: &str) -> Item;
```
PoB cũ không có `<SkillSet>` (Skill nằm thẳng dưới `<Skills>`) → một `SkillSet { title: "Default" }`.

- [ ] **Step 1: Tests** (`full.xml` viết tay: 2 ItemSet "Leveling"/"Endgame", 1 rare body armour, 1 unique, 1 jewel trong `<Sockets>`, 2 SkillSet, 1 bản cũ không SkillSet):
  - `parse_rare`: text
    ```
    Rarity: RARE
    Doom Shell
    Astral Plate
    Unique ID: abc
    Item Level: 84
    LevelReq: 62
    Implicits: 1
    +10% to all Elemental Resistances
    +95 to maximum Life
    {crafted}+30% to Cold Resistance
    {fractured}{range:0.5}+40 to Strength
    ```
    → rarity Rare, name "Doom Shell", base "Astral Plate", level_req 62, implicits = ["+10% to all Elemental Resistances"], explicits 3 dòng, dòng 2 `crafted`, dòng 3 `fractured` và text "+40 to Strength" (bỏ mọi `{...}` ở đầu).
  - `parse_unique_no_implicits` (`Implicits: 0`), `parse_magic_single_name_line` (Magic: base = dòng tên), `skips_metadata_lines` (`Quality:`, `Sockets:`, `Variant:`, `Selected Variant:`, `Radius:`, `Limited to:`, `Has Alt Variant` không vào explicits).
  - `item_sets_and_slots`, `skill_sets_and_main_gem`, `legacy_skills_without_skillset`, `jewel_sockets_of_active_spec`.
- [ ] **Step 2:** `cargo test -p pob` FAIL → **Step 3:** implement (dòng metadata nhận diện bằng tiền tố `^[A-Za-z ]+: ` thuộc danh sách cố định; mọi tiền tố `{...}` bị bỏ khỏi text) → **Step 4:** PASS → **Step 5: Commit** `feat(pob): items, item sets, skill sets, jewels`

### Task 2: Dữ liệu gem

**Files:** Create `tools/gem-import/{Cargo.toml,src/main.rs}`, `crates/build-guide/{Cargo.toml,src/lib.rs,src/gems.rs}`, `crates/build-guide/data/gems-3_30.json`

**Interfaces — Produces:**
```rust
pub struct GemInfo { pub name: String, pub tags: Vec<String> /* lowercase, vd "cold","spell","support" */, pub support: bool }
pub struct GemDb { by_name: HashMap<String, GemInfo> }
impl GemDb { pub fn bundled() -> &'static GemDb; pub fn get(&self, name: &str) -> Option<&GemInfo>; }
```
- [ ] Importer đọc PoB `src/Data/Gems.lua` (commit như cây passive, `55021d35`) bằng `mlua`, khoá theo `name`, `support` = `tags.support`.
- [ ] Tests: `bundled_has_cold_snap` (tags chứa "cold","spell"), `support_flag` ("Elemental Focus Support" hoặc tên PoB tương ứng là support), `case_insensitive_lookup`.
- [ ] Commit `feat(build-guide): gem data`

### Task 3: Tải PoB từ link

**Files:** Create `crates/build-guide/src/fetch.rs`

**Interfaces — Produces:**
```rust
pub fn download_url(link: &str) -> Option<String>;   // theo bảng Global Constraints; None = site không hỗ trợ
#[derive(Debug, thiserror::Error)] pub enum FetchError {
  #[error("Link này chưa được hỗ trợ")] Unsupported, #[error("Không tải được build: {0}")] Network(String),
  #[error("Trang trả về không phải mã PoB")] NotACode }
pub fn fetch_code(link: &str) -> Result<String, FetchError>;     // ureq, timeout 15 s
pub fn validate_code(body: &str) -> Result<String, FetchError>;  // trim; chứa '<' hoặc rỗng → NotACode; pob::decode_build_code lỗi → NotACode
```
- [ ] Tests: `maps_pobbin`, `maps_pobcodes`, `maps_poeninja_both_forms`, `maps_pastebin`, `unsupported_site`, `strips_query_and_trailing_slash`, `html_body_is_not_a_code`, `valid_code_passes`; `live_fetch` `#[ignore]`.
- [ ] Commit `feat(build-guide): fetch PoB codes from links`

### Task 4: Phân loại dòng core / hỗ trợ

**Files:** Create `crates/build-guide/src/classify.rs`

**Interfaces — Produces:**
```rust
pub enum Defense { Life, EnergyShield, Hybrid, Ward }
pub enum ModRole { Core, Support }
pub struct BuildProfile { pub keywords: Vec<String> /* lowercase */, pub defense: Defense }
impl BuildProfile { pub fn from_main_skill(gems: &[&GemInfo], defense: Defense) -> Self; }
pub fn classify(text: &str, p: &BuildProfile) -> ModRole;
```
Từ tag → keyword: `cold→["cold"]`, `fire→["fire"]`, `lightning→["lightning"]`, `chaos→["chaos"]`, `physical→["physical"]`, `spell→["spell"]`, `attack→["attack"]`, `projectile→["projectile"]`, `minion→["minion"]`, `totem→["totem"]`, `trap/mine→["trap"/"mine"]`, `area→["area of effect"]`, `duration→["duration"]`, `bow→["bow"]`, `melee→["melee"]`, cộng luôn `["critical", "damage over time"]` khi tag tương ứng (`critical`, `dot`/`damage_over_time`) có mặt. Thêm keyword theo gem support trong nhóm chính (lấy tag `cold` của "Hypothermia"…). Phòng thủ: Life → `"maximum life"`, ES → `"energy shield"`, Hybrid → cả hai, Ward → `"ward"`.
Luật: kháng (`"resistance"`) và thuộc tính (`"to strength"`, `"to dexterity"`, `"to intelligence"`, `"to all attributes"`) **luôn Support** trừ khi dòng cũng khớp keyword skill (vd "Cold Resistance" không khớp "cold" vì luật kháng ưu tiên → Support); `"+1 to level of all ... gems"` khớp keyword → Core; còn lại khớp bất kỳ keyword → Core, không khớp → Support.
- [ ] Tests: `cold_dot_mult_is_core`, `life_is_core_for_life_build`, `es_is_support_for_life_build`, `cold_res_is_support`, `strength_is_support`, `gem_level_matching_is_core`, `unrelated_is_support`, `case_insensitive`.
- [ ] Commit `feat(build-guide): core/support mod classification`

### Task 5: Mốc theo cấp

**Files:** Create `crates/build-guide/src/stages.rs`

**Interfaces — Produces:**
```rust
pub struct StageRule { pub title_match: String, pub from_level: u32, pub to_level: u32 }
pub struct Stage { pub title: String, pub from_level: u32, pub to_level: u32,
                   pub spec_index: Option<usize>, pub item_set_index: Option<usize>, pub skill_set_index: Option<usize> }
pub fn build_stages(build: &pob::PobBuild, rules: &[StageRule]) -> Vec<Stage>;
pub fn stage_for_level(stages: &[Stage], level: u32) -> usize;   // index
```
Mỗi rule → 1 Stage; spec/itemset/skillset được gán nếu tiêu đề chứa `title_match` (không phân biệt hoa thường); thiếu thì lấy bộ ở vị trí tương ứng theo thứ tự, rồi bộ cuối. Không có rule → chia các bộ có nhiều nhất (spec/itemset/skillset) đều trên 1–100, tiêu đề lấy từ bộ đó. Luôn đảm bảo stage đầu `from_level = 1`, stage cuối `to_level = 100`.
- [ ] Tests: `rules_match_titles`, `missing_title_falls_back_to_position`, `no_rules_splits_evenly`, `single_set_one_stage_1_to_100`, `level_picks_latest_start` (mốc chồng nhau), `level_above_all`.
- [ ] Commit `feat(build-guide): stages by level`

### Task 6: Catalog + ghép BuildGuide + lưu lựa chọn

**Files:** Create `crates/build-guide/src/{catalog.rs,guide.rs}`, `crates/build-guide/catalog/3_30.json`; Modify `crates/plan-store/src/lib.rs`

**Interfaces — Produces:**
```rust
pub enum Style { LeagueStarter, Budget, Endgame }
pub struct CatalogEntry { pub id: String, pub name: String, pub class: String, pub ascendancy: String, pub main_skill: String,
  pub style: Style, pub description: String, pub author: String, pub guide_url: String, pub pob_url: String,
  pub patch: String, pub defense: Defense, pub stages: Vec<StageRule> }
pub fn catalog() -> &'static [CatalogEntry];

pub struct GearSlot { pub slot: String, pub item: GuideItem }
pub struct GuideItem { pub rarity: pob::Rarity, pub name: String, pub base: String, pub core: Vec<String>, pub support: Vec<String>, pub implicits: Vec<String> }
pub struct GuideStage { pub stage: Stage, pub gems: Vec<pob::SkillGroup>, pub main_skill: Option<String>, pub gear: Vec<GearSlot>, pub jewels: Vec<GuideItem> }
pub struct BuildGuide { pub entry_id: String, pub plan: passive_tree::Plan, pub stages: Vec<GuideStage> }
pub fn make_guide(entry_id: &str, build: &pob::PobBuild, rules: &[StageRule], defense: Defense) -> BuildGuide;

// plan-store
impl PlanStore {
  pub fn cache_pob(&self, url: &str, code: &str) -> rusqlite::Result<()>;  pub fn cached_pob(&self, url: &str) -> rusqlite::Result<Option<String>>;
  pub fn choose_build(&self, character: &str, entry_id: &str) -> rusqlite::Result<()>;  pub fn chosen_build(&self, character: &str) -> rusqlite::Result<Option<String>>;
  pub fn see_character(&self, name: &str, class: &str, level: u32) -> rusqlite::Result<()>;
  pub fn characters(&self) -> rusqlite::Result<Vec<(String, String, u32)>>;  // mới nhất trước
}
```
`make_guide` dùng `passive_tree::build_plan` cho passive (giữ đúng thứ tự spec), gem chính = gem active của nhóm `main_active` có nhiều link nhất; gear bỏ slot Flask; jewel = item trong `jewel_sockets`; profile phân loại từ tag gem chính + support cùng nhóm.
- [ ] **Catalog:** ~12 build patch 3.30, đủ 7 class, mỗi build có `guide_url` và `pob_url` công khai (pobb.in / pob.codes / poe.ninja) **đã mở được và đọc ra mã hợp lệ**; ghi nguồn trong `description`. Không bịa link: build nào không xác minh được thì không đưa vào.
- [ ] Tests: `catalog_valid` (id duy nhất, `download_url(pob_url)` có giá trị, stages không rỗng, class thuộc 7 class), `guide_from_fixture` (dùng `full.xml`: 2 stage, gear có core/support, jewel 1), `choose_build_replaces_previous`, `characters_newest_first`, `pob_cache_roundtrip`, `no_build_chosen_returns_none`.
- [ ] Commit `feat(build-guide): catalog and build guide`

### Task 7: App — lệnh, watcher, overlay gem

**Files:** Modify `app/src-tauri/src/{commands.rs,watcher.rs,lib.rs}`

**Commands (thêm):** `list_catalog() -> Vec<CatalogEntry>`; `list_characters() -> Vec<(String,String,u32)>`; `choose_build(character, entry_id) -> Result<BuildGuide>` (tải hoặc lấy cache PoB, tạo plan passive và lưu như giai đoạn 1 với `character` = tên); `get_guide(character) -> Result<Option<(BuildGuide, usize /*stage hiện tại*/ , u32 /*level*/)>>`; `refresh_build(character)` (tải lại bỏ qua cache); `add_build_link(link)` (thêm vào catalog cá nhân trong SQLite, kiểu `Style::Endgame`, stages rỗng).
**Watcher:** mỗi `LevelUp` gọi `see_character`; payload thêm `stage_changed: Option<String>` (tên mốc mới) và `gems: Vec<String>` (gem chính + support của mốc) khi cấp vừa bước sang mốc mới.
- [ ] Tests (hàm thuần trong `watcher.rs`): `stage_change_detected` (lv 35→36 với mốc 1–35/36–100 → Some("Đầu map")), `no_stage_change_inside_stage`, `no_build_no_gem_hint`.
- [ ] Commit `feat(app): build library commands and stage hints`

### Task 8: UI

**Files:** Create `app/src/BuildPicker.svelte`, `app/src/BuildDetail.svelte`; Modify `app/src/App.svelte`, `app/src/Overlay.svelte`, `app/src/lib/api.ts`

- [ ] **App.svelte:** đầu trang chọn **nhân vật** (từ `list_characters`, mặc định mới nhất; chưa có → "Vào game và lên 1 cấp để app nhận nhân vật"). Nếu nhân vật chưa có build → `BuildPicker`, có → `BuildDetail` + nút "Đổi build". Phần dán mã PoB cũ chuyển vào mục "Nâng cao" (thu gọn).
- [ ] **BuildPicker:** 4 bộ lọc (Class, Ascendancy, Skill, Kiểu chơi) + danh sách thẻ; nút "Chọn build này". Ô "Thêm build từ link" (tuỳ chọn).
- [ ] **BuildDetail:** thanh mốc (mốc hiện tại tô sáng, bấm để xem mốc khác); 4 tab **Passive** (danh sách + ảnh cây như giai đoạn 1), **Gem** (từng nhóm; gem chính in đậm; support liệt kê), **Trang bị** (mỗi ô: tên/base; dòng core màu vàng, dòng hỗ trợ màu xám; nhãn "gợi ý tự động"), **Jewel**. Link "Hướng dẫn gốc".
- [ ] **Overlay:** khi `stage_changed` có giá trị, thêm khối "Sang mốc <tên>: đổi gem → <gem chính> + <support…>".
- [ ] `npm run build` 0 lỗi. Commit `feat(ui): build picker and guide`

### Task 9: Thử thật (Hieu)

- [ ] Cài `.msi` từ CI, chọn nhân vật, chọn một build trong thư viện, kiểm tra 4 tab và overlay khi lên cấp / sang mốc.
