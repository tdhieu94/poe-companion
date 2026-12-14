# Thiết kế: Thư viện build (POE1, patch 3.30 Covens of Umbra)

Bổ sung cho `2026-12-14-poe-companion-design.md`. Đã chốt với Hieu ngày 14/12/2026.

## Vì sao

Hieu không muốn dán mã Path of Building (PoB). App phải tự đề xuất build: Hieu chọn hướng build, app gợi ý theo **cấp nhân vật** passive, gem, jewel, trang bị (unique có giá; đồ rare chia **dòng core** và **dòng hỗ trợ**).

## Hướng đã chọn (Hieu chọn trên thẻ quyết định)

| Hướng | Được | Mất |
| --- | --- | --- |
| **Thư viện build từ hướng dẫn công khai (đã chọn)** | Chi tiết nhất (gem, jewel, đồ theo mốc), dùng lại engine giai đoạn 1 | Phụ thuộc người viết hướng dẫn; phải chọn lại build mỗi patch |
| App tự sinh build bằng luật | Không phụ thuộc ai | Gợi ý kém, làm rất lâu |
| Tự viết build bằng tay | Đúng ý | Cập nhật thủ công mỗi league |

PoB chỉ còn là định dạng dữ liệu nội bộ: app tự tải mã PoB từ link trong hướng dẫn.

## Trải nghiệm

1. **Chọn build:** lọc Class → Ascendancy → Skill chính → Kiểu chơi (League starter / Ít tiền / Cuối game). Thẻ build: tên, mô tả 1–2 câu, tác giả, link hướng dẫn gốc.
2. **Gắn với nhân vật:** app liệt kê nhân vật đã thấy trong log (tên, class, cấp). Chọn build cho nhân vật đó; không cần gõ tên.
3. **Theo cấp:** cấp lấy từ log. Mỗi build có các **mốc** (ví dụ Leveling 1–35, Đầu map 36–75, Cuối game 76–100). App tự chọn mốc theo cấp.
   - **Passive:** như giai đoạn 1 (overlay khi lên cấp).
   - **Gem:** nhóm gem của mốc, gem chính nổi bật; khi sang mốc mới overlay nhắc đổi gem.
   - **Trang bị:** từng ô. Unique: tên + giá poe.ninja (giai đoạn sau, tạm hiện tên). Rare: base + **dòng core** + **dòng hỗ trợ**.
   - **Jewel:** jewel trong các ô jewel của cây, cùng cách chia dòng.
4. **Thêm build từ link (tuỳ chọn):** dán link hướng dẫn/pobb.in/pob.codes/poe.ninja/pastebin để thêm vào thư viện cá nhân.

## Dữ liệu

- **Catalog** `catalog/3_30.json` đóng gói trong app: mỗi build có `id, name, class, ascendancy, main_skill, style, description, author, guide_url, pob_url, patch, defense (Life|EnergyShield|Hybrid|Ward), stages[{title_match, from_level, to_level}]`.
- **Tải PoB:** theo bảng site của PoB (`src/Modules/BuildSiteTools.lua`): `pobb.in/<id>` → `https://pobb.in/pob/<id>`; `pob.codes/b/<id>` → `https://api.pob.codes/<id>/raw`; `poe.ninja/(poe1/)pob/<id>` → `https://poe.ninja/poe1/pob/raw/<id>`; `pastebin.com/<id>` → `https://pastebin.com/raw/<id>`. Mã tải về được cache trong SQLite; chỉ tải lại khi người dùng bấm "Cập nhật".
- **Đọc thêm từ PoB:** Items (độ hiếm, tên, base, implicit/explicit, crafted/fractured), ItemSets (tiêu đề + ô → item), SkillSets/Skills/Gems (nhóm, gem, level, bật/tắt, gem chính), Sockets jewel trong Spec.
- **Gem data:** tag của gem từ PoB `src/Data/Gems.lua` (chuyển sang JSON như cây passive).

## Phân loại dòng core / hỗ trợ (luật, có thể sai)

- **Core:** dòng chứa từ khoá của kiểu sát thương / tag của skill chính (vd. Cold, Spell, Damage over Time, Minion, Projectile, Attack Speed, Critical), "+ level of ... gems" khớp tag, và dòng phòng thủ chính theo `defense` (Life → "maximum Life"; ES → "Energy Shield"…).
- **Hỗ trợ:** kháng, thuộc tính (Str/Dex/Int), và mọi dòng còn lại.
- Hieu sửa tay được (giai đoạn sau). Ghi rõ trong UI là "gợi ý tự động".

## Ngoài phạm vi lần này

Giá unique từ poe.ninja (giai đoạn Thị trường), tự sinh build, sửa tay phân loại dòng, POE2.

## Rủi ro

- Link hướng dẫn hết hạn hoặc tác giả cập nhật build → nút "Cập nhật" và báo lỗi rõ.
- Tiêu đề mốc trong PoB mỗi tác giả đặt khác nhau → catalog ghi `title_match` cho từng build; không khớp thì chia đều theo thứ tự.
