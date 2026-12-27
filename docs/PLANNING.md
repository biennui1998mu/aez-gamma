# Kế hoạch: Anh Em Zone Launcher

_Tạo ngày 2026-12-25._ Yêu cầu: [URD.md](URD.md). Dữ kiện kỹ thuật đã kiểm: [NOTES.md](NOTES.md).

## Mục tiêu

Một app Windows thay cả GAMMA Launcher lẫn cửa sổ MO2: cài, cập nhật, thêm mod, sắp xếp, chơi, và đồng bộ với bạn.

## Kiến trúc

Tauri 2 + Rust (lõi, không phụ thuộc giao diện, test được bằng thư mục giả) + React/TypeScript (giao diện). Bộ cài NSIS.

| Phần của lõi | Việc |
|---|---|
| `instance` | Tìm và đọc bản cài: đường dẫn, profile, `modlist.txt`, `meta.ini`, phiên bản |
| `modlist` | Đọc/ghi giữ nguyên định dạng MO2, đổi thứ tự, nhóm, gộp 3 bên, hoàn tác |
| `archive` | zip/7z/rar, nhận dạng gốc `gamedata`, FOMOD, chống đường dẫn thoát ra ngoài |
| `gamma` | Đọc danh sách GAMMA, tính phần thay đổi, tải, ghép theo đúng thứ tự, vá |
| `apply` | Dựng ở chỗ tạm, kiểm, rồi mới thay; có nhật ký để chạy lại hoặc lùi |
| `doctor` | Tìm mod thiếu, rỗng, sai; đề nghị cách sửa |
| `launch` | Nạp mod ảo rồi mở game |
| `sync`, `git`, `hash` | Đẩy và lấy list qua repo GitHub, dấu vân tay file, so config hai máy |
| `job`, `web` | Chạy chương trình ngoài có nhật ký, dừng được; tải bằng curl |

## Quy tắc không được phá

1. **Bản đang chơi không bao giờ hỏng giữa chừng.** Tải → kiểm md5 → giải nén ra chỗ tạm cùng ổ → kiểm có nội dung → đổi tên thay thế. Bản cũ chỉ bỏ sau khi bản mới đã vào chỗ. Không có md5 thì kiểm giải nén trọn vẹn.
2. **Mod chỉ được coi là đủ khi có nội dung**, không phải khi có thư mục.
3. **Cập nhật giữ phần của người dùng.** Gộp 3 bên: danh sách GAMMA cũ, GAMMA mới, danh sách hiện tại. Mod tự thêm giữ vị trí theo mod đứng cạnh; mod GAMMA mà người dùng đã bật/tắt thì giữ lựa chọn; MCM và exe xrRazom giữ nguyên. Mọi thay đổi có bản sao để lùi.
4. **Không tự vượt chống bot.** ModDB mở trong cửa sổ trình duyệt của app; hiện ô xác minh thì chờ người dùng bấm, rồi app tự bắt file tải về (không hỏi chỗ lưu).
5. **Không im lặng khi lỗi.** Cuối mỗi lần cài phải nói rõ: đủ hay thiếu mod nào, bấm gì để sửa.
6. **Vẫn tương thích MO2:** không đổi bố cục `mods/`, `profiles/`; MO2 đang mở thì app không ghi.

## Đang làm: các chặng

**Chặng 0, 1, 2 và phần đồng bộ của chặng 3 xong phần code (26/12/2026)**, chờ anh Sơn dùng thử trên bản cài thật. Số đo ở [NOTES.md](NOTES.md).

| Chặng | Kết quả dùng được |
|---|---|
| 0. Thử kỹ thuật | Trả lời bằng số: mở game bằng `usvfs` từ Rust; tải ModDB trong WebView2 của Tauri tới đúng thư mục; danh sách 900 dòng kéo mượt |
| 1. Dùng trên máy anh Sơn | Nhận bản cài có sẵn, nút Chơi, danh sách mod, kéo thả cài mod + FOMOD, sắp xếp, hoàn tác, kiểm mod thiếu/rỗng |
| 2. Cập nhật GAMMA | Tính thay đổi, tải, kiểm, thay an toàn, gộp danh sách, sửa mod thiếu |
| 3. Máy bạn | Đồng bộ qua GitHub (xong), bộ cài `.exe` (xong), cài GAMMA từ đầu (chưa) |
| 4. Co-op | So config hai máy, chỉ bên cần sửa; tự cập nhật app |

## Còn lại

- Chơi vào màn và vào phòng co-op bằng app (mới mở tới menu chính).
- Kéo file từ Explorer vào cửa sổ bằng tay (mới giả lập sự kiện thả file).
- Chạy một bản cập nhật GAMMA thật trên bản cài thật (hiện chưa có bản mới để chạy).
- Cài GAMMA từ đầu trên máy trắng, kiểm co-op, app tự cập nhật.

## Quyết định

- **Mod đơn giản cài ngay khi thả**, không hỏi; chỉ hỏi khi có lựa chọn, đã có bản cũ, hoặc đang có mod trống mà file có thể lấp vào.
- **Nạp mod:** thử `usvfs` trực tiếp ở chặng 0. Không ổn thì gọi `ModOrganizer.exe` chạy ngầm. Không chép mod vào thư mục game.
- **Giấy phép:** `usvfs` là GPL-3.0 nên app theo GPL-3.0.
- **Đồng bộ chứa cả file của mod tự thêm** (anh Sơn quyết 26/12/2026, thay quyết định cũ "chỉ chứa danh sách"). Mod có sẵn trong GAMMA thì chỉ ghi tên, ai cũng có sẵn.
- **Không đưa chương trình (`.exe`, `.dll`, `.bat`...) qua đồng bộ,** cả khi đẩy lẫn khi lấy: ai ghi được vào repo thì không được chạy mã trên máy người khác. Exe của xrRazom đồng bộ bằng **tên bản** (27/12/2026): app của người lấy tải đúng bản đó từ trang của tác giả và kiểm mã, không lấy file chạy từ repo.
- **Save chỉ được thêm vào, không đè và không nằm trong hoàn tác** (27/12/2026): lấy list của người khác không được làm mất tiến độ chơi của ai.
- **File để nguyên, không nén thành gói:** đổi một mod thì chỉ gửi phần đổi, xem được trên GitHub. Không dùng Git LFS vì hạn mức băng thông miễn phí nhỏ hơn một lần tải của nhóm.
- **Thử nghiệm trên bản sao.** `G:\Anomaly` và `G:\GAMMA` chỉ đọc cho tới khi anh Sơn cho phép app ghi.

## Rủi ro

- `usvfs` hoặc cách tiêm vào tiến trình có thể bị phần mềm diệt virus chặn (máy anh Sơn có Kaspersky). Đo ở chặng 0.
- ModDB đổi trang hoặc chặn WebView2: luôn có đường lùi là người dùng tự tải rồi kéo file vào, app nhận ra bằng md5.
- Dung lượng: riêng GIMP bung ra đã hơn 10 GB; đo tổng `mods` + `downloads` ở chặng 0 và phải kiểm chỗ trống trước khi bắt đầu.
- GAMMA đổi định dạng danh sách: đọc lỗi thì dừng, không đoán.
