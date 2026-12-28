# Concept giao diện: đứng trước Zone, tay cầm PDA

Cả cửa sổ là **một cảnh trong Zone, đang sống**: sương trôi, tro bay, và một cái bẫy dị thường xoáy giữa đường. Người chơi đứng ở rìa, bấm Chơi là đi vào. Mọi việc khác (mod, đồng bộ, nhật ký) làm trên **PDA**: một tấm máy đưa lên trước mặt, cảnh phía sau mờ đi.

Bạo tay ở đúng một chỗ: cảnh sống. PDA, chữ và nút giữ yên lặng, gọn. Người dùng chính không rành máy, nên mỗi lúc chỉ một nút nổi bật, câu chữ là lời thường.

Chất liệu lấy từ chính bản game của người chơi: ảnh là màn hình chờ (khổ 3:1), màu chữ là `ui_6`, `ui_7`, `ui_8` trong `color_defs.xml`.

## Bố cục

Bốn màn: **Chơi**, **Mod**, **Đồng bộ**, **Nhật ký**. Mỗi màn đúng một nút hổ phách.

```
Chơi                                       Mod, Đồng bộ, Nhật ký
┌──────────────────────────────────┐       ┌──────────────────────────────────┐
│ ANH EM ZONE  Chơi Mod …     ↶ ↷ ⚙│       │ ANH EM ZONE  Chơi Mod …     ↶ ↷ ⚙│
│                                  │       │ ┌──────────────────────────────╲ │
│            cảnh sống      (xoáy) │       │ │ nội dung                      │ │
│                                  │       │ │                               │ │
│ SẴN SÀNG VÀO ZONE                │       │ ├───────────────────────────────┤ │
│ 702/864 mod đang bật…            │       │ │ trạng thái   dải mod   [nút]  │ │
│ ▏▏▏▏▏▏▏▏ dải mod ▏▏▏▏▏▏▏▏▏▏▏▏▏▏▏ │       │ ╲───────────────────────────────┘ │
│ [ Chơi ] [Cập nhật]  bản, nơi đó │       │        cảnh, mờ và tối            │
└──────────────────────────────────┘       └──────────────────────────────────┘
```

- **Màn Chơi:** cảnh tràn kín. Góc dưới trái: câu trạng thái thật to, dòng phụ, dải mod, nút Chơi. Góc dưới phải: tên nơi trong cảnh và các bản đang dùng. Mỗi lần mở app một cảnh khác. Máy không có ảnh thì chỉ còn sương trên nền tối.
- **PDA:** một tấm có hai góc vát (trên phải, dưới trái), cách mép cửa sổ 24 px nên vẫn thấy Zone xung quanh. Đáy PDA là **thanh máy** cao 76: trạng thái, dải mod (màn Mod), nút của màn đó, luôn cùng một chỗ.
- **Màn Mod:** danh sách dày như Mod Organizer, bên phải là bảng chi tiết của thứ đang chọn: ảnh, mô tả, nút, rồi mod trùng file. Chuột phải vào hàng thì có đủ việc làm được với hàng đó.
- **Màn Đồng bộ:** list của từng người, mỗi người một hàng có dải mod của họ. Dòng đầu ghi đang đẩy kèm gì, có nút phụ "Đổi". Người đẩy được list thì thấy thêm ai có quyền đẩy; người chỉ lấy list thì không thấy phần đó, và nút chính đổi theo việc họ làm được.
- **Màn Nhật ký:** chữ chạy của git, curl, 7-Zip, đúng như chúng in ra.
- **Màn đầu khi chưa có GAMMA:** vẫn là màn Chơi, câu trạng thái "Chưa có GAMMA", nút chính "Cài từ đầu", nút phụ "Đã có GAMMA". Đang cài dở thì "Đang cài dở" với nút chính "Cài tiếp". Hàng thẻ lúc này chỉ có hai: Bắt đầu, Cài từ đầu.
- **Màn Cài đặt từ đầu:** PDA, bên trái là các bước, bên phải là nhật ký (chỉ hiện khi đang chạy; trước đó bên phải là lời hướng dẫn). Thanh máy ở đáy: câu trạng thái và nút "Cài". Mỗi bước một hàng (mẫu Bước cài). Người đã có thứ gì thì đổi ngay ở hàng đó, không có trang phụ.
- **Giới thiệu:** hộp thoại thường, mở bằng cách bấm tên app ở góc trái trên, hoặc từ Cài đặt. Là **thẻ liên lạc trong PDA** của một stalker: phù hiệu bên trái, bên phải là tên, phe, nghề, tần số. Dưới là lời của người làm app, rồi phần cảm ơn.
- Việc dài bắt đầu thì app tự chuyển sang Nhật ký. Chuyển đi chỗ khác được; khi đó phần trăm hiện ngay trên thẻ Nhật ký.
- **Kéo file vào:** PDA lùi đi, dị thường dời ra giữa và mạnh lên, hiện "Thả ra để cài". Ở màn nào cũng vậy.
- Cửa sổ 1120 × 740, nhỏ nhất 820 × 460, tự thu lại cho vừa màn hình (laptop 1366 × 768 phóng 150% chỉ còn khoảng 911 × 470). Hẹp hơn 1000 px thì lề PDA còn 12 và bảng chi tiết đè lên danh sách.

## Cảnh sống (chi tiết đáng nhớ của app)

Vẽ bằng một shader WebGL trên ảnh. Mỗi chuyển động ứng với một điều có thật:

| Điều gì | Cảnh làm gì |
|---|---|
| App đang mở trước mặt | sương trôi chậm, tro bay, camera lia rất nhẹ theo con trỏ; gần đi nhanh hơn xa |
| Rê vào nút Chơi | dị thường xoáy mạnh lên |
| Bấm vào cảnh | **ném một con bu lông**: vòng sóng lan ra; trúng dị thường thì nó phóng điện |
| Có việc đang chạy | dị thường sáng nhịp chậm |
| Kéo file vào | dị thường ra giữa, hút |
| Game đang chạy | **phát xạ**: một làn sóng đỏ lan từ nút Chơi ra cả bầu trời, rồi đứng yên. Thoát game thì trời trở lại |

Cảnh **ngừng vẽ** khi cửa sổ không được chọn, khi PDA đang mở, và khi game đang chạy, để không lấy sức máy của game. Tối đa 30 khung một giây. Không có WebGL thì hiện ảnh đứng yên. `prefers-reduced-motion`: một khung đứng yên.

## Dải mod

Mỗi mod là một vạch đứng, theo đúng thứ tự trong danh sách, trái là nạp trước, phải là nạp sau và thắng. Các nhóm cách nhau 4 px, mod tự thêm sáng hơn mod của GAMMA. Mỗi vạch rộng tối đa 12 px. Đang bật thì sáng, tắt thì mờ, mod tự thêm cao hết dải; trống hoặc thiếu thì đỏ và cao hết dải. Rê chuột hiện tên, bấm thì nhảy tới mod đó. Cao 44 ở màn Chơi, 32 ở thanh máy, 24 ở hàng người chơi. Không vẽ vạch nào không ứng với một mod.

## Màu

| Token | Giá trị | Dùng cho |
|---|---|---|
| `soot` | `#12110e` | nền sau cùng, chữ trên nút chính, nền nhật ký |
| `plate` | `#1e1c17` | mặt PDA, hộp thoại |
| `plate-2` | `#2b2820` | hàng đang rê, ô nhập, nút phụ |
| `plate-3` | `#40392b` | hàng đang chọn, nút phụ đang rê |
| `seam` | `#4a4333` | viền PDA, đường kẻ |
| `bone` | `#f0e6d2` | chữ chính |
| `tan` | `#d8ba8c` | tiêu đề, tên nhóm, thẻ đang mở (`ui_8` của game) |
| `ash` | `#a89e8b` | chữ phụ |
| `amber` | `#ee9b17` | **chỉ** nút chính, viền focus, vạch tiến độ (`ui_7` của game) |
| `rust` | `#f0684a` | lỗi, mod trống |
| `moss` | `#a3bd7c` | chỉ dòng "xong" trong nhật ký |

App chỉ có nền tối.

## Chữ

**Big Shoulders Stencil** (OFL, đóng kèm app, đủ dấu tiếng Việt) cho chữ phun sơn: chữ khuôn như trên cửa hầm và thùng đạn. Chỉ dùng ở cỡ lớn: câu trạng thái, nút Chơi, "Thả ra để cài", và tên app. **Big Shoulders** (cùng nhà, nét liền) cho tiêu đề và nút chính ở cỡ nhỏ hơn, vì nét cắt làm khó đọc dấu tiếng Việt. **Bahnschrift** (có sẵn trong Windows) cho mọi chữ còn lại, dự phòng Segoe UI. Số dùng `tabular-nums`.

| Cỡ | Dùng cho |
|---|---|
| 88 / 800 khuôn, viết hoa; câu dài hơn 20 chữ cái thì 58; cửa sổ thấp thì nhỏ theo | câu trạng thái ở màn Chơi |
| 30 / 800 khuôn | nút Chơi |
| 22 / 750 nét liền (nút 20 / 800) | tiêu đề hộp thoại, trạng thái ở thanh máy, nút chính ở thanh máy |
| 14 / 400 | chữ thường |
| 12 / 400 | tên mod trong danh sách, chữ phụ, tác giả, số đếm |

Cỡ chữ và hàng thu lại khoảng một phần mười ở bản 0.5.1 vì anh Sơn thấy hơi to: thấy được nhiều mod hơn trong một màn. Bản 0.7.0 danh sách mod dày hẳn như Mod Organizer theo ý anh Sơn ("bé bé như mod organizer"); các màn khác giữ cỡ cũ. Không nhỏ hơn 12 vì dấu tiếng Việt dính vào nhau.

Chỉ câu trạng thái ở màn Chơi và tên app viết hoa, vì chữ phun khuôn ngoài đời viết hoa.

## Biểu tượng app

Mũi tên `amber` (đường vào) giữa ba cung `tan` đang xoáy (dị thường), trên tấm `plate` vát hai góc như PDA. Gốc: `src-tauri/icons/source.svg`.

## Khoảng cách

Bội số của 4. Lề màn Chơi 40, lề PDA 24, trong PDA và hộp thoại 24, giữa các khối 16, trong nút 6 × 12. Hàng mod cao 22, hàng nhóm cao 26, lề trong danh sách 16. Góc: PDA và hộp thoại vát 20, nút chính vát 12 ở dưới phải, còn lại bo 2.

## Mẫu dùng lại (mỗi thứ đúng một mẫu)

| Thứ | Mẫu |
|---|---|
| Nút chính | nền `amber`, chữ `soot` khuôn, một góc vát. Mỗi màn một nút |
| Nút phụ | nền `plate-2`, viền `seam`, chữ `bone`; trên cảnh thì nền `soot` 70% |
| Nút hình | ô 32 × 32, hình 16, luôn có nhãn khi rê chuột |
| Bật/tắt mod | ô vuông 16, bật thì đầy `bone` và có dấu tích |
| Hàng | chữ trái, số đếm phải, cắt bằng … |
| Trùng file | chọn một mod thì những mod liên quan ghi ngay trên hàng, chữ `tan` 12: "bị đè" (mod đang chọn thắng nó) hoặc "đè lên" (nó thắng mod đang chọn). Không tô màu hàng: màu nền chỉ dành cho hàng đang chọn |
| Số mod | trên thanh công cụ, chữ phụ: "702/864 mod đang bật", đang tìm hoặc lọc thì "12 mod khớp". Luôn ghi cả tổng, cùng kiểu "bật/tổng" với hàng nhóm |
| Phù hiệu | biểu tượng app cỡ 112 trên nền `soot`, viền `seam`. Bấm vào là ném một con bu lông: ba cung xoáy một vòng 900 ms, lời bên dưới đổi sang câu khác. Hết năm con thì quay lại lời đầu. Chỉ có ở Giới thiệu |
| Cảm ơn | mỗi dòng: ai (chữ `bone`), đã làm gì (chữ `ash`). Dòng cuối đếm tác giả mod **thật** trong danh sách của người chơi, mở ra xem được tên và số mod của từng người. Chưa có GAMMA thì không có dòng đó |
| Thu gọn / mở hết | một nút hình trên thanh công cụ, đổi hình theo việc nó sẽ làm. App nhớ nhóm nào đang thu gọn |
| Menu chuột phải | tấm `plate-2` viền `seam` bo 2, mỗi dòng cao 28 chữ 14, phím tắt ở bên phải bằng `ash`, nhóm việc cách nhau một đường kẻ. Việc không làm được lúc này thì mờ đi, không biến mất |
| Ảnh của mod | khung ngang 16:10 nền `soot` ở đầu bảng chi tiết, ảnh nằm trọn trong khung, không cắt. Nhiều ảnh thì có nút lùi, tới và số "2/5". Bấm vào ảnh thì mở hộp thoại rộng. Mod không có ảnh thì không có khung |
| Mô tả của mod | chữ thường `bone`, cao tối đa 7 dòng rồi có "Xem hết". Không có mô tả thì không ghi gì, chỉ còn nút mở trang mod |
| Chờ | vạch `amber` dưới hộp thoại đầy dần theo phần trăm thật; không biết phần trăm thì chỉ ghi chữ |
| Việc dài | vạch 3 px trên thanh máy (ở màn Chơi: trên dải mod) đầy dần bằng `amber`, theo số thật; chưa biết tổng thì không vẽ |
| Bước cài | hàng cao tối thiểu 72: ô vuông 16 bên trái (đúng mẫu Bật/tắt: xong thì đầy `bone` có dấu tích, đang làm thì viền `amber`, chưa làm thì viền `seam`), tên 14/600, dòng chữ phụ nói đang có gì hoặc sẽ tải bao nhiêu, bên phải là nút phụ hoặc link "Trang tải". Không đánh số: dấu tích đã nói thứ tự. Hàng đang chạy có dòng phụ đổi theo việc thật |
| Hàng của người chơi | cao 80: tên 14/600, dòng chữ phụ 12, dải mod cao 24, nút phụ "Lấy list" bên phải. Quyền đẩy là một dòng chữ phụ dưới tên: "Được đẩy list", "Chưa nhận lời mời", "Không còn quyền đẩy". Người có quyền mà chưa đẩy thì vẫn có hàng, chỗ dải mod ghi "Chưa đẩy list nào", không có nút |
| Nhật ký | chữ Cascadia Mono 12 (đây là chữ của chương trình, cần thẳng cột), nền `soot`. Lệnh màu `bone`, lời chương trình `ash`, xong `moss`, lỗi `rust`. Đang ở cuối thì tự cuộn theo, kéo lên thì đứng yên |
| Có bản mới | góc dưới phải màn Chơi ghi bản đang dùng, và **một** nút phụ cạnh nút Chơi. GAMMA và xrRazom chỉ có nút, không bật hộp thoại. Một thứ có bản mới thì nút gọi tên nó ("Cập nhật xrRazom"), nhiều thứ thì "Cập nhật" |
| Chọn thứ cập nhật | một hộp thoại cho cả GAMMA, xrRazom và app: mỗi thứ một hàng công tắc (mẫu Phần đi kèm), dưới hàng là chi tiết mở ra được. Chỉ hiện thứ có bản mới; các thứ còn lại gom vào một dòng chữ phụ "… đã mới nhất". Thứ chưa cài (xrRazom) thì công tắc để tắt |
| Popup bản mới | hộp thoại thường, tự bật khi app có bản mới hoặc người mình lấy list vừa đẩy bản mới. Tiêu đề nói cái gì mới, dưới là các dòng "có gì mới", hai nút: Để sau và nút chính. Lúc tải dùng đúng mẫu Chờ. Không bật khi đang chơi, đang chạy việc dài hay đang mở hộp thoại khác |
| Phiên bản đang dùng | một hàng trong Cài đặt ghi cả ba bản, một nút "Kiểm tra" |
| Phần đi kèm | hàng có công tắc, đúng mẫu công tắc trong Cài đặt: tên 14/600, dòng chữ phụ nói chuyện gì sẽ xảy ra. Dùng cả khi đẩy lên và khi lấy về; chỉ hiện phần thật sự có |
| Báo kết quả | một dòng nổi trên thanh máy, ở màn Chơi thì dưới hàng thẻ, tự ẩn sau 6 giây, có nút Hoàn tác nếu lùi được |
| Lỗi | cùng chỗ với báo kết quả, vạch trái `rust`, không tự ẩn |
| Trống | một câu nói phải làm gì tiếp, không hình minh họa |
| Hỏi lại | hộp thoại giữa màn, khi xóa hẳn, chơi khi có mod trống, và trước khi lấy list hoặc cập nhật: nói rõ sẽ thêm, đổi, tắt gì và tải bao nhiêu |

## Chuyển động

- **Mở app:** cảnh hiện từ tối trong 900 ms, câu trạng thái hiện như phun sơn từ trái sang, dải mod chạy theo. Một lần duy nhất.
- **Đưa PDA lên, hạ PDA xuống:** 340 ms, `cubic-bezier(.2,.8,.2,1)`, chỉ `transform`; cảnh mờ và tối đi cùng lúc. Giữa hai màn trên PDA thì chỉ nội dung mờ chéo 140 ms, tấm máy đứng yên.
- Hàng đang kéo đi theo con trỏ; chỗ sẽ thả hiện vạch `amber` 2 px. Thả xong hàng vừa chuyển sáng nền 600 ms.
- Còn lại đổi màu trong 120 ms.
- `prefers-reduced-motion`: bỏ hết, đổi trạng thái ngay.

## Ngôn ngữ

Tiếng Việt là gốc, tiếng Anh là bản dịch. Mặc định là tiếng Việt kể cả khi Windows tiếng Anh, vì nhóm dùng tiếng Việt mà nhiều máy cài Windows tiếng Anh. Hàng đầu tiên trong Cài đặt là "Ngôn ngữ (Language)", viết cả hai thứ tiếng để ai lỡ đổi cũng tìm lại được. Đổi là thấy ngay, không mở lại app.

Tiếng Anh giữ đúng giọng của tiếng Việt: lời thường, câu ngắn. Từ dùng thống nhất: list, group (nhóm), overwrites (đè), Undo, Sync, Log, Play. Chữ tiếng Anh dài hơn nên mọi màn phải soi ở cả hai thứ tiếng, ở cỡ cửa sổ nhỏ nhất.

Không dịch: tên mod, tên nhóm, lời chương trình khác in ra, và những gì app ghi vào file hay repo.

## Câu chữ

- Gọi đúng việc: "Chơi", "Cài mod", "Gỡ", "Hoàn tác". Nút "Gỡ" thì báo kết quả là "Đã gỡ …".
- Lỗi nói chuyện gì xảy ra và làm gì tiếp, không xin lỗi, không ghi mã lỗi ở câu chính (mã nằm trong "Chi tiết").
- "Nạp sau sẽ thắng" thay cho "priority"; "đè file" thay cho "conflict"; "nhóm" thay cho "separator"; "Đồng bộ lên GitHub" và "Lấy list" thay cho "push", "pull".
