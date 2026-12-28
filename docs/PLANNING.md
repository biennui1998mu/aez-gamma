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
| 3. Máy bạn | Đồng bộ qua GitHub (xong), bộ cài `.exe` (xong), cài GAMMA từ đầu (xem mục 0.6.0) |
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

## Cài từ đầu ngay trong app (28/12/2026, bản 0.6.0)

Yêu cầu: "Thêm hướng dẫn, link down, setup folder trong aez luôn được không, kiểu tải app, đã down thì trỏ folder, chưa down thì ấn 1 nút là down được về. Tôi muốn nó vừa hoàn thiện cho người mới vào vẫn cài full được 1 cách dễ dàng và hoàn thiện cho cả người đã cài đã chơi rồi vẫn cài app dùng được luôn".

**Hai lối vào ở màn đầu:** "Cài từ đầu" và "Đã có GAMMA". Máy đã có GAMMA ở chỗ quen thuộc thì app tự nhận, không hỏi gì (như trước).

**Không dùng gói `GAMMA RC3.7z`** (12 GB, chỉ có ở Mediafire, Mega, Gofile). Trong gói đó chỉ có Mod Organizer, ba kho GitHub của GAMMA và công cụ. App lấy từng thứ ở đúng chỗ gốc, có mã kiểm:

| Thứ | Nguồn | Tải | Kiểm bằng |
|---|---|---|---|
| 7-Zip 26.06, Git 2.56.1, Mod Organizer 2.5.2 | GitHub của tác giả | 0,3 GB | sha256 ghi sẵn trong app |
| Visual C++, DirectX (chỉ khi Windows thiếu) | Microsoft | 0,1 GB | chữ ký số của Microsoft |
| Anomaly 1.5.3 | ModDB, trang tải 277404 | 9,7 GB | sha256 do nhóm GAMMA công bố |
| Ba kho của GAMMA | GitHub, tải từng phần 250 file | khoảng 5 GB | Git tự kiểm |
| 422 file mod | ModDB (384), GitHub (38) | khoảng 31 GB | md5 trong danh sách của GAMMA |

`ModOrganizer.exe`, `usvfs_x64.dll` trong bản trên GitHub giống từng byte với bản nằm trong RC3.

**Chỗ trống cần: 150 GB** (Anomaly 18, mod 80, file tải 31, kho 6, công cụ 1, chỗ giải nén tạm 14). Tính phần đã có trong thư mục đích vào, nên cài tiếp không bị báo thiếu chỗ oan.

**Các bước, làm lần lượt.** Mỗi bước tự nhìn đĩa để biết đã xong chưa, nên tắt máy ở bất kỳ đâu rồi bấm "Cài tiếp" đều chạy tiếp:

| Bước | Coi là xong khi |
|---|---|
| Windows | có đủ `vcruntime140_1`, `msvcp140`, `concrt140`, `d3dx9_43`, `d3dx11_43` trong System32 |
| Công cụ | có `7z.exe`, `ModOrganizer.exe`, và một Git dùng được |
| Anomaly | có `AnomalyLauncher.exe`, `bin`, `db`, `fsgame.ltx`, và file đánh dấu giải nén dở không còn |
| Kho GAMMA | không thiếu file nào trong commit đã chọn |
| Mod | từng mod: thư mục có `meta.ini` (ghi sau cùng) và có file |
| Lắp vào game | `modlist.txt` được ghi. Đây là dấu "đã cài xong", ghi sau hết mọi thứ |

**Bản GAMMA được chốt ở lần bấm đầu** (commit của ba kho và danh sách tải), để cài hai ngày không thành nửa cũ nửa mới. Xong rồi thì phần kiểm bản mới thường ngày lo tiếp.

**Tình huống:**

| Tình huống | App làm gì |
|---|---|
| đã cài và đang chơi, app tìm thấy hoặc được trỏ tới | dùng luôn, không hỏi, không sửa file |
| có hai bản GAMMA trên máy | màn đầu, bấm "Đã có GAMMA" để chọn |
| bấm "Cài từ đầu" nhưng chỗ đó đã có GAMMA cài xong | không cho cài đè, chỉ sang "Đã có GAMMA" |
| cập nhật GAMMA, xrRazom hoặc app, và hoàn tác các lần đó | không bao giờ đụng tới `appdata\user.ltx` (phím, chuột, đồ họa), dù file còn y như GAMMA để lại, đã sửa, hay đang thiếu. Save cũng vậy |
| cài GAMMA lần hai lên cùng một Anomaly | file cũ của người chơi cất cạnh bản cất lần trước (`user.ltx-2`), không bao giờ xóa |
| Git trên máy cũ hơn 2.45 | cài từ đầu thì tải Git riêng; bản GAMMA có sẵn vẫn dùng Git cũ như trước |
| tắt ngang lúc Git đang tải | app dọn file khóa Git để lại rồi chạy tiếp |
| phần mềm diệt virus xóa mất file của Anomaly ngay khi giải nén | nói rõ, giữ file nén; bấm lại thì giải nén lại |
| trỏ vào GAMMA mới giải nén từ RC3, chưa cài mod | nhận ra là chưa cài xong, mời cài nốt vào đúng thư mục đó, dùng lại những gì đã có |
| đã tải file `Anomaly-1.5.3-Full.2.7z` | chọn file (hoặc kéo vào); đúng sha256 thì dùng, không tải lại, không xóa file của người chơi |
| đã giải nén Anomaly | chọn thư mục; so các file trong `db` với mã md5 đi kèm bản gốc (khoảng 20 giây) rồi mới dùng |
| Anomaly đó có mod riêng trong `gamedata`, `db\mods`, hoặc file `db` khác bản gốc | dừng, nói rõ GAMMA cần bản sạch, mời tải bản sạch. Không đụng vào bản đó. Kiểm trước khi tải mod. Chính GAMMA cũng đặt 200 file vào `gamedata`, nên chỉ tính file không có trong danh sách của GAMMA |
| Anomaly đó đang chơi riêng, chỉ khác exe và `user.ltx` | dùng được; file bị GAMMA thay cất vào `.aez\trash\goc`, save không đụng tới |
| file Anomaly sai mã | nói file hỏng hoặc sai bản, không dùng |
| thư mục đích nằm trong Users, Program Files, Windows, ổ USB, ổ mạng, có dấu tiếng Việt, hoặc dài quá 40 chữ | không nhận, nói lý do ngay ở màn chọn |
| ổ còn 120 GB, thư mục đích chưa có gì | không cho bấm, nói thiếu 30 GB |
| ổ còn 60 GB, trong thư mục đích đã có 95 GB cài dở | cho cài tiếp (60 + 95 ≥ 150) |
| giữa chừng ổ còn dưới 5 GB | dừng, nói ổ sắp đầy |
| từ chối cài Visual C++ hoặc DirectX, hoặc cài hụt | vẫn cài tiếp, cuối cùng nhắc và để nút thử lại |
| ModDB bị chặn ngay từ đầu | dừng trước khi tải gì lớn, nói bật VPN |
| ModDB hỏi có phải người không | hiện cửa sổ ModDB, người chơi tự tích; app không bấm hộ |
| ba file ModDB liền nhau không tải được | dừng, nói ModDB ngừng trả lời, bấm "Cài tiếp" sau. Không ngồi chờ 15 phút cho từng file trong 384 file |
| một file ModDB lẻ hỏng, hoặc sai mã | bỏ qua, ghi tên, cài tiếp; mod đó hiện là "đang trống" và nút "Tải lại mod trống" lo sau |
| đóng cửa sổ ModDB | dừng, giữ những gì đã tải |
| tắt app, mất điện khi đang giải nén một mod | mod đó và các mod xong trong hai phút trước đó làm lại (file có thể rỗng dù có tên), mod khác thì giữ |
| tắt app khi đang tải Anomaly từ ModDB | 9,7 GB đó tải lại từ đầu (ModDB không cho tải nối qua cửa sổ). Màn cài nói trước điều này |
| máy sắp ngủ | app giữ máy thức trong lúc có việc dài |
| có bản app mới khi đang cài | chờ cài xong mới bật popup (luật sẵn có) |
| cài xong | sang Đồng bộ, mời lấy list của bạn. GAMMA gốc cũng chơi được ngay |

**Thời gian** (47 GB tải, 384 trang ModDB khoảng 8 giây mỗi trang, giải nén chạy song song với tải): mạng 50 Mbps khoảng 3 giờ, 200 Mbps khoảng 1 giờ rưỡi. App nói "vài giờ", không hứa số.

**Đường tự làm tay:** mỗi thứ phải tải có một link "Trang tải" bên cạnh, và một link tới hướng dẫn chính thức. File mod tự tải bằng tay thì bỏ vào `GAMMA\downloads`, đúng md5 thì app dùng.

**Không làm:** tự thêm loại trừ cho phần mềm diệt virus (giảm bảo vệ của máy người khác); phát lại file của game hay mod từ chỗ khác.

## Ai đẩy được list (28/12/2026, bản 0.6.1)

Yêu cầu: "chỉ có những ai được add vào repo mod mới có khả năng push bản đồng bộ mod lên git, launcher sẽ detect được có những bản của ai, ai có khả năng push".

GitHub là chỗ giữ quyền: ai không phải cộng tác viên của repo thì GitHub từ chối lệnh push, app có bị sửa cũng vậy. App chỉ hỏi và nói ra cho rõ. Lấy list thì không cần tài khoản.

| Người đang mở app | App hỏi GitHub | Thanh máy ở màn Đồng bộ |
|---|---|---|
| chưa đăng nhập, hoặc đăng nhập đã hết hạn | không hỏi | nói chỉ người được mời mới đẩy được; nút "Đăng nhập GitHub". Đăng nhập xong thì về lại màn này, chưa đẩy gì |
| đăng nhập, không được mời | quyền của mình, lời mời của mình | nói vẫn lấy list được và nhờ ai; nút đẩy khóa |
| đăng nhập, có lời mời chưa nhận | như trên | nút "Mở lời mời"; quay lại cửa sổ app thì tự hỏi lại |
| cộng tác viên | danh sách cộng tác viên | nút "Đồng bộ lên GitHub"; mỗi người một dòng quyền |
| chủ repo | thêm lời mời đang chờ | như trên, có cả người chưa nhận lời mời |
| đăng nhập, GitHub không trả lời | | nút đẩy vẫn mở; lúc đẩy app hỏi lại, và GitHub vẫn là chỗ quyết định |

- Danh sách cộng tác viên chỉ người đẩy được mới xem được (luật của GitHub). Người chỉ lấy list thì thấy có list của ai, không thấy ai có quyền. App không chép danh sách đó vào repo, vì repo công khai.
- Có list mà không còn trong danh sách cộng tác viên: ghi "Không còn quyền đẩy", list vẫn lấy được.
- Tên trên GitHub không phân biệt hoa thường nên so như vậy. Lời mời quá hạn coi như không có.

## Màn Mod (28/12/2026, bản 0.7.0)

Yêu cầu: "collapse/expand all, ảnh description, cần xem app mod organizer có tính năng nào ok thì bổ sung thêm", "cho nhỏ item trong mod hơn, bé bé như mod organizer".

**Lấy từ Mod Organizer:** hàng dày, thu gọn và mở hết, nhớ nhóm đang thu gọn, menu chuột phải, chuyển thẳng tới một nhóm, cài lại từ file cũ, mở trang mod, đánh dấu mod trùng file ngay trên danh sách, ảnh và mô tả.

**Không lấy:** nhiều profile (đã có list của từng người ở Đồng bộ), tab Data và Overwrite, endorse của Nexus, cột tùy chỉnh.

**Ảnh và mô tả lấy ở đâu.** Theo thứ tự, có cái nào dùng cái đó:

1. File nằm sẵn trong thư mục mod, ngoài phần của game: `fomod/info.xml`, readme, ảnh chụp. Trên máy anh Sơn: 62 mod có ảnh, 133 mod có file đọc, trong 827 mod.
2. Mod kéo vào app từ 0.7.0 thì app giữ lại các file đó ở `.aez-about/` trong thư mục mod (tối đa 12 ảnh, mỗi ảnh 5 MB). Trước đây bị bỏ đi lúc cài. Thư mục này không lên GitHub khi đồng bộ.
3. Mod có trang GitHub (31 mod): README và ảnh trong đó, tải khi chọn mod, giữ 7 ngày ở `.aez/pages`.
4. Mod ở ModDB (449 mod): **không tự lấy được.** ModDB bắt xác minh người với mọi chương trình đọc trang, và app không vượt qua bước đó. App có nút mở trang mod trong trình duyệt.

**Dữ liệu từ người khác** (`meta.ini` đi theo list của bạn bè, README trên mạng):

| Thứ | App làm gì |
|---|---|
| link trang mod | chỉ nhận `http` và `https`, chỉ mở khi người chơi bấm, trong trình duyệt của họ |
| đường dẫn file gốc để cài lại | chỉ nhận đường dẫn có chữ ổ đĩa hoặc tên file trong `downloads`; đường dẫn mạng `\\\\máy\\...` thì bỏ, vì chỉ cần hỏi tới là Windows gửi tên đăng nhập sang máy đó |
| mô tả | luôn hiện như chữ thường, không bao giờ như HTML |
| ảnh trong README | chỉ từ máy chủ ảnh của GitHub, tối đa 12 |
| README | tải tối đa 200 KB; kho không có README thì nhớ 7 ngày, không hỏi lại |

**Chuyển tới nhóm:** mod vào cuối nhóm đó, nên thắng các mod khác trong nhóm. "Cuối danh sách" là thắng tất cả.

**Cài lại** chỉ có ở mod tự thêm và khi file gốc còn trên máy. App so cỡ file với lần cài trước; khác cỡ (một mod khác cùng tên file, như `main.zip` của GitHub) thì hộp thoại nói rõ trước khi thay. Mod của GAMMA có cách lắp riêng, dùng "Tải lại mod trống".

## Giới thiệu và ngôn ngữ (28/12/2026, bản 0.8.0)

Yêu cầu: "làm thêm mục kiểu about tác giả là tôi,.. gì đấy cho hay", "làm thêm cả đa ngôn ngữ".

**Giới thiệu** chỉ ghi điều đã công khai: tên, tài khoản GitHub, link mã nguồn. Không có email, không có ảnh chân dung.

**Ngôn ngữ.** Câu tiếng Việt nằm nguyên trong code và cũng là khóa để tra bản dịch, nên đọc code vẫn thấy ngay app nói gì.

| Chỗ | Cách làm |
|---|---|
| Giao diện | đánh dấu bằng `t`: ``t`Thêm ${n} mod` `` tra khóa `Thêm {0} mod` trong `src/lang/en.ts` |
| Phần Rust | vẫn trả câu tiếng Việt. Giao diện dịch lúc hiện, bằng `say(...)`: tra đúng câu trước, rồi tới câu có chỗ trống (`{0} chưa đẩy xong list nào.`), chỗ trống lại được dịch tiếp |
| Số nhiều | `{0|s}` thêm s khi khác 1; `{0|is|are}` chọn một trong hai |
| Hộp chọn file của Windows | giao diện gửi tiêu đề sang |
| Thiếu bản dịch | hiện câu tiếng Việt, không bao giờ trống |

Phần Rust không biết gì về ngôn ngữ: lịch sử hoàn tác ghi trên đĩa vẫn dịch được khi đổi tiếng, và không có hai bản của cùng một câu lỗi.

**Kiểm:** `src/lang.test.ts` đọc toàn bộ mã nguồn (trang và Rust), báo lỗi khi có câu chưa dịch, câu chưa đánh dấu `t`, hoặc bản dịch thừa. Thêm một thứ tiếng là thêm một file và một dòng.

**Chưa dịch:** "có gì mới" của mỗi bản phát hành, vì chỉ viết tiếng Việt.

## Còn lại

- Chơi vào màn và vào phòng co-op bằng app (mới mở tới menu chính).
- Kéo file từ Explorer vào cửa sổ bằng tay (mới giả lập sự kiện thả file).
- Chạy một bản cập nhật GAMMA thật trên bản cài thật (hiện chưa có bản mới để chạy).
- Tải trọn 384 trang ModDB trong một lần cài từ đầu (mới tải thật 2 mod), kiểm co-op.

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
