# Concept giao diện: bức tường sơn hai màu

Hành lang các tòa nhà Liên Xô cũ trong Zone luôn sơn hai màu: nửa dưới sơn dầu xanh, nửa trên để vôi, giữa có một vạch kẻ. App dùng đúng bức tường đó. **Phần sơn** là chỗ hành động và trạng thái (nút Chơi). **Phần vôi** là chỗ nội dung (danh sách mod). Vạch sơn là thứ duy nhất di chuyển lớn.

Người dùng chính là người không rành máy, mở app để chơi. Vì vậy mỗi lúc chỉ có một nút nổi bật, và câu chữ nói bằng lời thường.

## Bố cục

- **Màn Chơi:** phần sơn cao khoảng 60% cửa sổ, có tên trạng thái, dải mod và nút Chơi.
- **Màn Mod:** phần sơn hạ xuống thành thanh đáy 96 px, vẫn giữ trạng thái, dải mod, nút Chơi. Danh sách chiếm phần trên.
- **Kéo file vào:** phần sơn dâng lên gần kín cửa sổ, hiện "Thả ra để cài".
- Cửa sổ 1120 × 740, nhỏ nhất 820 × 560. Hẹp hơn 1000 px thì bảng chi tiết đè lên danh sách thay vì đứng cạnh.

## Dải mod (chi tiết riêng của app)

Mỗi mod là một vạch đứng, theo đúng thứ tự trong danh sách, trái là nạp trước, phải là nạp sau và thắng. Các nhóm cách nhau 4 px, mod tự thêm sáng hơn mod của GAMMA để thấy ngay phần mình đã cài. Ít mod thì mỗi vạch rộng tối đa 12 px, không phình thành khối. Đang bật thì sáng, tắt thì mờ, trống hoặc thiếu thì đỏ gỉ và cao hết dải. Rê chuột hiện tên, bấm thì nhảy tới mod đó. Không vẽ vạch nào không ứng với một mod.

## Màu

| Token | Giá trị | Dùng cho |
|---|---|---|
| `lime` | `#1c211f` | phần vôi, nền chính (ban đêm) |
| `lime-2` | `#252b28` | hàng đang rê, ô nhập, hộp thoại |
| `line` | `#38413d` | đường kẻ, viền ô |
| `paint` | `#24493f` | phần sơn |
| `paint-2` | `#2f5c50` | nền nút phụ trên phần sơn, hàng đang chọn |
| `stripe` | `#101513` | vạch kẻ giữa hai phần |
| `bone` | `#ebe5d6` | chữ chính |
| `ash` | `#a3aca6` | chữ phụ |
| `sign` | `#f4c430` | vàng biển báo: **chỉ** nút chính và viền focus |
| `rust` | `#e8704f` | lỗi, mod trống |

App chỉ có nền tối.

## Chữ

Bahnschrift (có sẵn trong Windows, đủ dấu tiếng Việt), dự phòng Segoe UI. Số dùng `tabular-nums`.

| Cỡ | Dùng cho |
|---|---|
| 44 / 600, `wdth 85` | câu trạng thái ở màn Chơi |
| 22 / 600 | tiêu đề hộp thoại, trạng thái ở thanh đáy |
| 15 / 400 | chữ thường, tên mod |
| 13 / 400 | chữ phụ, tác giả, số đếm |

Không viết hoa cả câu.

## Khoảng cách

Bội số của 4. Lề cửa sổ 24, lề hộp thoại 24, giữa các khối 16, trong nút 8 × 16. Hàng mod cao 36, hàng nhóm cao 44. Góc bo 4 cho ô và nút, 8 cho hộp thoại.

## Mẫu dùng lại (mỗi thứ đúng một mẫu)

| Thứ | Mẫu |
|---|---|
| Nút chính | nền `sign`, chữ `stripe`. Mỗi màn một nút |
| Nút phụ | nền `paint-2` hoặc trong suốt có viền `line`, chữ `bone` |
| Nút hình | ô 32 × 32, hình 18, luôn có nhãn khi rê chuột |
| Bật/tắt mod | ô vuông 18, bật thì đầy `bone` và có dấu tích |
| Hàng | chữ trái, số đếm phải, cắt bằng … |
| Chờ | vạch sơn dưới hộp thoại đầy dần theo phần trăm thật; không biết phần trăm thì chỉ ghi chữ |
| Báo kết quả | một dòng nổi ngay trên phần sơn, tự ẩn sau 6 giây, có nút Hoàn tác nếu lùi được |
| Lỗi | cùng chỗ với báo kết quả, vạch trái `rust`, không tự ẩn |
| Trống | một câu nói phải làm gì tiếp, không hình minh họa |
| Hỏi lại | hộp thoại giữa màn, chỉ khi xóa hẳn hoặc chơi khi có mod trống |

## Chuyển động

- Phần sơn đổi độ cao: 260 ms, `cubic-bezier(.2,.8,.2,1)`, chỉ dùng `transform`.
- Hàng đang kéo đi theo con trỏ; chỗ sẽ thả hiện vạch `sign` 2 px. Thả xong hàng vừa chuyển sáng nền 600 ms.
- Còn lại đổi màu trong 120 ms. Đứng yên thì không có gì chạy.
- `prefers-reduced-motion`: bỏ hết, đổi trạng thái ngay.

## Câu chữ

- Gọi đúng việc: "Chơi", "Cài mod", "Gỡ", "Hoàn tác". Nút "Gỡ" thì báo kết quả là "Đã gỡ …".
- Lỗi nói chuyện gì xảy ra và làm gì tiếp, không xin lỗi, không ghi mã lỗi ở câu chính (mã nằm trong "Chi tiết").
- "Nạp sau sẽ thắng" thay cho "priority"; "đè file" thay cho "conflict"; "nhóm" thay cho "separator".
