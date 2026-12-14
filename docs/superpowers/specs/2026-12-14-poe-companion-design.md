# Thiết kế hệ thống hỗ trợ POE1

Bản đầy đủ, có thể bình luận: https://claude.ai/artifact/7xfsBG3cWqHKAnjdrrFPDb (14/12/2026)

Một app desktop Windows viết bằng Rust (Tauri 2) giúp chơi Path of Exile 1: overlay hiện node passive nên lấy khi lên cấp, trang Thị trường tìm vật phẩm đang tăng giá, trang Build gợi ý nâng cấp. App chỉ đọc và hiển thị, không thao tác trong game.

## Mục tiêu

Hieu dùng một mình khi chơi POE1. (14/12/2026: Hieu đổi sang làm POE1 trước, POE2 sau.)

1. **Leveling:** khi lên cấp, overlay hiện node passive (và sau này gem) nên lấy tiếp, theo build mục tiêu.
2. **Thị trường:** vật phẩm giá cao và đang tăng giá trong league hiện tại.
3. **Build:** từ mã Path of Building (Community), gợi ý node, gem, món đồ nâng cấp tiếp, kèm giá.

Thành công: dán mã PoB một lần, overlay dẫn đường suốt leveling; mỗi ngày mở Thị trường một lần để biết đồ nào đáng tiền.

## Phạm vi

Làm: chỉ POE1, league thử thách hiện tại; Windows; một người dùng; overlay chỉ hiển thị.
Không làm (MVP): POE2 (làm sau); tự tính DPS; lấy meta build từ poe.ninja; đăng nhập/nhiều người dùng/máy chủ.
Thất bại dù vẫn chạy: gửi phím/chuột hoặc đọc bộ nhớ game; overlay che màn hình hay làm giật game; gọi poe.ninja dày tới mức bị chặn.

## Ràng buộc

- GGG: không gửi input, không đọc bộ nhớ. Chỉ đọc `logs/Client.txt` và vẽ cửa sổ nằm trên game.
- Dòng lên cấp: `: <Tên> (<Class>) is now level <N>`.
- Game phải chạy Windowed / Windowed Fullscreen.
- poe.ninja: chỉ API economy POE1 (`/poe1/api/economy/leagues`, `.../exchange/current/overview`, `.../stash/current/item/overview`, `.../stash/current/currency/overview`). Cập nhật ~1 giờ, cache ~5 phút. User-Agent rõ ràng, ETag, không gọi dồn dập. App gọi tối đa vài lần/giờ, cache trên máy.
- Build: mã export PoB (base64 + zlib + XML). Dữ liệu cây passive từ repo PathOfBuildingCommunity/PathOfBuilding, `src/TreeData/3_30/tree.lua`.
- App không biết node đã lấy; đi theo kế hoạch, người chơi đánh dấu.

## Hướng xây dựng

| Hướng | Được | Mất |
| --- | --- | --- |
| **1. Một app desktop gồm tất cả (đã chọn)** — Tauri 2, lõi Rust + UI web | Một thứ để cài, dùng chung dữ liệu | Lâu hơn web app thuần |
| 2. Web app + overlay riêng | Mỗi phần đơn giản | Hai chương trình, phải đồng bộ |
| 3. Dựa vào Exile-UI + poe.ninja | Nhanh nhất | Khó tuỳ biến |

Hieu chọn Rust → Tauri 2 thay Electron (nhẹ hơn, hỗ trợ cửa sổ trong suốt, luôn trên, click-through).

## Các phần

- **Lõi Rust:** theo dõi log; lấy giá (60 phút, ETag, lưu SQLite làm lịch sử); đọc PoB; cây passive + tìm đường; kế hoạch theo nhân vật.
- **Overlay:** góc màn hình, trong suốt, click-through. Lên cấp → 3 node tiếp theo + số điểm tới notable kế, tự ẩn sau 10 giây. Phím tắt bật/tắt; khi bật nhận chuột để đánh dấu "đã lấy", có ảnh cây thu nhỏ tô đường đi.
- **Thị trường:** tên, loại, giá (Divine/Chaos), thay đổi 24h/7 ngày, sparkline, số lượng bán. Tab Đang tăng (tăng giá 7 ngày, bỏ món ít lượt bán và dưới ngưỡng giá), tab Giá cao; lọc loại, tìm tên, theo dõi + báo vượt mốc; bấm mở trang trade chính thức.
- **Build:** dán mã PoB; kế hoạch passive (nối các bản cây, ưu tiên notable gần nhất, mastery kèm lựa chọn, kéo đổi thứ tự); kế hoạch gem theo cấp; nâng cấp đồ unique kèm giá, rẻ → đắt.

## Lộ trình

| Giai đoạn | Kết quả | Xong khi |
| --- | --- | --- |
| 1. Overlay leveling | App chạy, dán mã PoB, kế hoạch passive, overlay khi lên cấp | Chơi Act 1 không cần mở PoB |
| 2. Thị trường | Đang tăng / Giá cao, lọc, theo dõi, lịch sử giá | Top 10 tăng giá tuần trong một cú bấm |
| 3. Build nâng cao | Gem trên overlay, nâng cấp đồ kèm giá | Overlay nhắc gem đúng cấp |
| 4. Item filter | Xuất `.filter` theo giá hiện tại từ filter nền | Game nạp được, unique đắt nổi bật |

## Quyết định của Claude (Hieu sửa được)

Svelte + TypeScript; SQLite; league mặc định = league trade mới nhất; giá ≥ 1 Divine hiện Divine, dưới đó Chaos; mã chỉ một bản cây → notable gần nhất trước; ngưỡng trending chỉnh trong cài đặt; test tự động cho log, PoB, tìm đường.

## Đã chốt với Hieu

POE1 trước (POE2 sau); app desktop Windows; Rust/Tauri 2; repo GitHub riêng tư; Hieu tự thử overlay trong game.
