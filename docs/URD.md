# Yêu cầu người dùng: Anh Em Zone Launcher

## Vấn đề và người dùng

Anh Sơn và nhóm bạn chơi STALKER Anomaly + G.A.M.M.A. co-op bằng xrRazom. Hiện phải dùng GAMMA Launcher, Mod Organizer 2, chép exe bằng tay và so mod bằng script. Người dùng chính của app là **người bạn không rành máy**.

Nguyên văn anh Sơn (25/12/2026):

> Cài đặt giờ khó quá, từ "G:\Anomaly", "G:\GAMMA" hãy build cho tôi 1 "real" app vừa quản lý mod, vừa update được launcher gamma, bạn tôi cài ấn 1 nút chạy luôn, muốn thêm mod nào thì sẽ add mod như mod organizer hiện tại, nhưng những cái khác cần hỗ trợ support cài đặt dễ hơn

> Muốn cài thêm mod nào, kéo vào launcher là được, và có thể sắp xếp

Chuyện thật tối 25/12, app phải làm cho không xảy ra nữa:

1. Bộ cài GAMMA dọn bản cũ rồi tải hụt 4 mod (494, GIMP 461, SSS 190, Atmospherics 290), không báo gì. Ba thư mục còn vỏ rỗng hoặc gần rỗng, MO2 vẫn hiện là đang bật.
2. Cập nhật GAMMA đặt lại thứ tự mod, tắt 34 mod tự thêm, đè MCM và exe của xrRazom.
3. Hai máy cùng 624 mod, cùng tên, cùng thứ tự, vẫn bị host từ chối vì nội dung config khác nhau. So tên là không đủ.
4. Hai máy cài cùng một mod nhưng tick lựa chọn FOMOD khác nhau (SoulCrystal).

Bổ sung 26/12/2026:

> lấy github để làm db, up mod lên đấy, link repo: https://github.com/biennui1998mu/gamma-mods … App sẽ kéo list mod về để mấy thằng không cần phải tự down nữa, up cả sắp xếp nữa, sẽ có nút đồng bộ lên github, ấn thì commit + push thẳng lên main, nhưng sẽ lưu riêng folder mà người push, hơi nặng nhưng chịu khó. Làm lại giao diện cho đẹp tý, gammar mà có update thì cũng sẽ báo rồi update ở đấy, có zone hiển thị cli update, download thì tốt, khi update thì phải mở vpn, nếu bạn bypass qua cái đấy được thi tốt, không thì để mọi người mở vpn bình thường cũng được.

Bổ sung 27/12/2026:

> hỗ trợ File chạy (.exe) của xrRazom, save và cài đặt MCM được đồng bộ

Bổ sung 28/12/2026:

> bộ cài cần tích hợp khả năng check + nâng cấp version của xrRazom,... các kiểu luôn

> "G:\GAMMA\.Grok's Modpack Installer\G.A.M.M.A. Launcher.exe" cái này cũng có check update, tích hợp luôn

## Phạm vi

**Có:** cài mới từ đầu; nhận bản cài có sẵn; một nút Chơi; danh sách mod (bật/tắt, kéo sắp xếp, nhóm, tìm, hoàn tác); kéo thả file zip/7z/rar để cài, có FOMOD; cập nhật GAMMA; kiểm và sửa mod thiếu/hỏng; đồng bộ list, file mod tự thêm, bản xrRazom, save và cài đặt MCM qua repo GitHub của nhóm; kiểm co-op; bộ cài `.exe`.

**Không:** vượt captcha hay chống bot của ModDB; phân phát lại file mod có sẵn trong G.A.M.M.A.; tài khoản, máy chủ riêng; game khác; Linux.

## Tiêu chí nghiệm thu

1. Trỏ app vào `G:\Anomaly` và `G:\GAMMA`: hiện đúng số mod, đúng thứ tự và nhóm như MO2, không sửa file nào.
2. Nút Chơi mở game với đủ mod, người dùng không thấy MO2.
3. Kéo một file `.zip`/`.7z`/`.rar` vào cửa sổ là cài được, kể cả file có FOMOD hoặc thư mục bọc ngoài; mod mới nằm ở nhóm mod tự thêm và bật sẵn.
4. Kéo mod đổi thứ tự, đóng mở app và mở MO2 đều thấy thứ tự mới; hoàn tác được.
5. Xóa nội dung một mod GAMMA trong bản thử: app phát hiện, nói tên mod, bấm Sửa là đủ lại, đúng md5.
6. Ngắt mạng hoặc tắt app giữa lúc cập nhật: bản đang chơi vẫn nguyên và chơi được; mở lại thì tải tiếp.
7. Sau khi cập nhật GAMMA: mod tự thêm, thứ tự, MCM, `user.ltx`, save và exe xrRazom còn nguyên, hoàn tác xong cũng vậy.
8. Máy bạn chưa có gì: cài app, chọn list của bạn trong repo, bấm một nút, chỉ phải chọn ổ và tick ô xác minh khi ModDB hỏi.
9. Hai máy lệch config: app nói tên mod lệch và bên nào cần sửa, trước khi vào phòng.
10. Bấm Đồng bộ lên GitHub: mod tự thêm đang bật và thứ tự lên `main`, chỉ trong thư mục của người bấm. Dừng giữa chừng thì list cũ của người đó vẫn lấy được, lần sau đẩy tiếp phần còn lại.
11. Bấm Lấy list của một người: xem trước sẽ thêm, đổi, tắt gì; xong thì danh sách giống máy người đó; hoàn tác được.
12. GAMMA có bản mới thì app báo ở màn Chơi, cập nhật tại chỗ, thấy được lệnh và tiến độ, có nút Dừng.
13. Đẩy và lấy list kèm xrRazom, cài đặt MCM, save; mỗi phần bật tắt riêng. Lấy xong thì `bin/` giống máy người đẩy từng byte, MCM giống máy người đẩy, save của người lấy còn nguyên. Hoàn tác trả lại exe và MCM cũ.

14. Có bản mới của GAMMA, xrRazom hoặc app thì màn Chơi có nút cập nhật; một hộp thoại chọn từng thứ. Nâng xrRazom xong thì file game và mod đều giống gói của tác giả từng byte, mod tự thêm và save còn nguyên, hoàn tác trả lại bản cũ.
15. Bộ cài app trong repo bị sửa, thiếu chữ ký, hoặc là bản cũ hơn thì app không nhận.
17. Chọn một mod thì thấy mô tả và ảnh nếu file mod hoặc trang GitHub của nó có; mod có ghi trang gốc thì mở được trang đó. Danh sách thu gọn, mở hết được bằng một nút, và chuột phải vào hàng thì có các việc làm được với hàng đó.
16. Chỉ cộng tác viên của repo mod đẩy được list. Màn Đồng bộ cho thấy có list của ai; người đẩy được thì thấy thêm ai có quyền đẩy. Lấy list thì không cần đăng nhập.
18. Bấm tên app hoặc vào Cài đặt thì mở được Giới thiệu: ai làm app, bản đang dùng, giấy phép, mã nguồn, cảm ơn ai, và mọi tác giả có mod trong danh sách.
19. Đổi ngôn ngữ trong Cài đặt thì mọi chữ của app đổi ngay, kể cả lỗi và nhật ký, trong lúc việc dài đang chạy cũng được. Mở lại app vẫn nhớ.

## Câu hỏi còn mở

- 34 mod tự thêm lấy từ đâu (link gốc)? App nhập từ `meta.ini` và `G:\Download`, thiếu link thì hỏi người tạo gói.
- Repo mod nên để công khai hay riêng? Đang công khai, chứa mod của nhiều tác giả.
- Có đưa app lên GitHub để bạn tải và tự cập nhật không? Cần anh Sơn đồng ý trước khi tạo repo.
