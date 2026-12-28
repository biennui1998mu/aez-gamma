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

## Cập nhật mọi thứ từ một chỗ (28/12/2026, bản 0.4.0)

Yêu cầu: "bộ cài cần tích hợp khả năng check + nâng cấp version của xrRazom,... các kiểu luôn".

**Tự kiểm lúc mở app, không hỏi:** GAMMA, xrRazom, app. Ba việc chạy cùng lúc, việc nào không có mạng thì im lặng. Mod tự thêm không kiểm: 30 trên 34 mod của anh Sơn không ghi nguồn tải; bản mới của chúng đi theo list của bạn bè.

**Khi nào mời lên xrRazom mới.** So **ngày phát hành**, không so số (tên bản thử không xếp được). Đích luôn là bản chính thức mới nhất có gói Slim kèm mã sha256.

| Đang dùng | Bản chính thức mới nhất | App làm gì |
|---|---|---|
| 1.5-dev (17/12) | 1.6 (26/12) | mời lên 1.6 |
| 1.6 | 1.6 | im lặng |
| 1.6, có 1.7-dev mới hơn | 1.6 | im lặng; bản thử chỉ vào được phòng cùng bản thử |
| 1.7-dev (sau 26/12) | 1.6 | im lặng, không hạ cấp |
| bản tác giả đã gỡ khỏi trang, app nhớ là ra trước 1.6 | 1.6 | mời lên 1.6 |
| bản đã gỡ, app nhớ là ra sau 1.6 | 1.6 | im lặng, không hạ cấp |
| bản đã gỡ, không nhớ ngày | 1.6 | không tự mời; bấm Kiểm tra thì hiện, công tắc tắt, nói rõ là không biết bản nào mới hơn |
| tự build | 1.6 | không tự mời; bấm Kiểm tra mới hiện, và nói rõ |
| chưa cài | 1.6 | không tự mời; bấm Kiểm tra thì hiện, công tắc tắt |
| exe đã 1.6 nhưng mod còn 1.5 | 1.6 | bấm Kiểm tra thì hiện, chỉ thay mod |

**Nâng xrRazom gồm hai phần trong một lần đổi:** file game (`Anomaly/`) và mod `xrRazom Co-op`, vì hai phần phải cùng bản. Mod dựng bằng chính bảng cài của tác giả, trả lời sẵn: đã chép file game, đang dùng G.A.M.M.A., còn lại theo mục tác giả khuyên. Dựng xong kiểm lại: mọi file trong `gamedata/` và `gamma/gamedata/` của gói phải có mặt. Bảng cài đổi khác tới mức không trả lời được thì dừng, không đổi gì, và mời kéo file vào để tự chọn. Mod giữ tên, chỗ và công tắc cũ. Nhận ra mod bằng file `xrr*.script`, không bằng tên.

**Đúng thứ đã xem trước:** tính lại mà ra một bản xrRazom khác bản người chơi đã đồng ý thì dừng, mời kiểm tra lại.

**Còn mod GAMMA chưa tải được** thì vẫn cập nhật app: link hỏng có thể hỏng mãi, và mở lại app thì màn Chơi vẫn báo số mod đang trống.

**Thứ tự:** GAMMA, rồi xrRazom, rồi app. Tác giả xrRazom dặn cập nhật GAMMA trước (thiếu thì game văng lúc tải), và cập nhật GAMMA có thể đổi file game nên phần xrRazom tính lại ngay trước khi lắp. GAMMA còn mod tải hụt thì vẫn đi tiếp; GAMMA lỗi hẳn hoặc bị dừng thì dừng cả chuỗi. App ở cuối vì phải đóng app.

**GAMMA Launcher:** app đã kiểm đúng nguồn của nó (commit của ba kho và danh sách tải), nên không cần mở nó để cập nhật. Số bản của chính Launcher chỉ có trên trang GAMMA (nhãn `launcher-v8.6` trong README) và file chỉ phát qua Mega, Mediafire, Discord, không kèm mã kiểm. App so số đó với bản trong file exe; có bản mới thì báo và mở trang hướng dẫn, không tự tải.

**App tự nâng:** xem mục dưới.

## Phát hành cho người chỉ chơi (28/12/2026, bản 0.5.0)

Yêu cầu: "phát hành mà mọi người chỉ cần tải về cái là dùng được luôn, nếu có lỗi, fix gì thì mọi người sẽ có nút update hoặc có trigger update (bật popup)". Chỉ anh Sơn và một người nữa push; người chơi chỉ tải file exe.

**Chỗ tải:** GitHub Releases của `aez-gamma`. Mỗi bản có ba file cùng tên ở mọi bản: `Anh-Em-Zone-Setup.exe`, `app.json`, `app.json.sig`. Nhờ vậy link `releases/latest/download/Anh-Em-Zone-Setup.exe` luôn là bản mới nhất. App hỏi `app.json` ở cùng chỗ: không cần Git, không cần đăng nhập, không cần chọn thư mục GAMMA trước, không tính vào hạn 60 lần một giờ của GitHub.

**App chỉ nhận** khi `app.json` đúng chữ ký với khóa công khai có sẵn trong app, số bản lớn hơn bản đang chạy, và bộ cài đúng sha256. Người chiếm được chỗ phát hành mà không có khóa thì không gửi được chương trình lạ, cũng không đưa được bản cũ trở lại.

**Khi nào bật popup.** Hỏi lúc mở app, rồi mỗi 30 phút khi app đang mở và không bận.

| Tình huống | App làm gì |
|---|---|
| mở app, có bản app mới | bật popup ngay |
| bấm Để sau | không bật lại bản đó tới lần mở app sau; nút "Cập nhật app" vẫn ở màn Chơi |
| đã Để sau 0.5.1, rồi có 0.5.2 | bật popup cho 0.5.2 |
| đang chơi, đang chạy việc dài, đang mở hộp thoại hay cài mod | chờ xong mới bật |
| chưa chọn thư mục GAMMA | vẫn bật |
| app không đọc được danh sách mod, hoặc đọc quá 15 giây | vẫn hỏi bản mới và bật popup, vì đó là lúc cần bản vá nhất |
| giao diện hỏng hẳn | màn hình lỗi có nút Cập nhật app |
| không có mạng | im lặng, 30 phút sau hỏi lại |
| tải hụt hoặc bộ cài bị chặn | popup nói lỗi, có Thử lại và Để sau; app đang có vẫn dùng được |
| người mà máy này đã lấy list vừa đẩy list mới hơn | bật popup "… vừa đẩy list mới", bấm thì sang bước xem trước như mọi lần |
| có cả app mới và list mới | app trước, list sau |
| chính máy này đẩy list đó | im lặng |
| chưa từng lấy list của ai | không báo list |

GAMMA và xrRazom có bản mới thì vẫn chỉ là nút ở màn Chơi: tải lâu, và xrRazom cả nhóm phải lên cùng lúc.

**Hai người phát triển:** số bản chỉ ghi một chỗ, `Cargo.toml`. Tăng số, thêm mục cùng số vào `CHANGELOG.md`, push `main`: GitHub Actions chạy kiểm, đóng gói, cài thử trên máy Windows sạch, ký, cho **bộ cài thật của bản trước** tự nâng lên bản này, đạt mới phát hành. Push mà không tăng số thì chỉ kiểm. Khóa ký nằm ở secret `AEZ_APP_KEY` của repo; chưa có secret thì máy đó dừng trước bước ký và nói ra.

## Còn lại

- Chơi vào màn và vào phòng co-op bằng app (mới mở tới menu chính).
- Kéo file từ Explorer vào cửa sổ bằng tay (mới giả lập sự kiện thả file).
- Chạy một bản cập nhật GAMMA thật trên bản cài thật (hiện chưa có bản mới để chạy).
- Cài GAMMA từ đầu trên máy trắng, kiểm co-op.
- Chạy thật bước app tự cài bản mới của chính nó (mới diễn tập với bộ cài giả).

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
