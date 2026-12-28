# Anh Em Zone Launcher

App Windows để chơi STALKER Anomaly + G.A.M.M.A. cùng nhóm bạn, thay cho cửa sổ Mod Organizer 2 và GAMMA Launcher.

## Tải về

**[Tải Anh-Em-Zone-Setup.exe](https://github.com/biennui1998mu/aez-gamma/releases/latest/download/Anh-Em-Zone-Setup.exe)** (khoảng 2,5 MB, Windows 10 hoặc 11)

1. Chạy file vừa tải. Windows hiện "Windows protected your PC" thì bấm **More info**, rồi **Run anyway**: bộ cài chưa mua chứng chỉ của Microsoft nên máy nào cũng hỏi lần đầu.
2. Mở app, bấm **Chọn thư mục** và chỉ tới thư mục GAMMA (chỗ có file `ModOrganizer.exe`).
3. Mở **Đồng bộ**, bấm **Lấy list** ở người bạn muốn chơi cùng, rồi quay lại bấm **Chơi**.

Máy cần cài sẵn Anomaly và G.A.M.M.A.; chưa có thì làm theo mục dưới trước. Không cần tài khoản GitHub: chỉ người đẩy list mới cần.

Có bản mới thì app tự bật thông báo, bấm **Cập nhật** là xong.

## Máy chưa có gì thì bắt đầu từ đây

Game miễn phí, không cần mua STALKER. Làm đúng thứ tự, theo [hướng dẫn chính thức của G.A.M.M.A.](https://github.com/Grokitach/Stalker_GAMMA/wiki/Installing-GAMMA) (trang đó đổi thì tin trang đó).

**Chuẩn bị**

- Ổ cứng trong máy còn trống ít nhất 150 GB, tốt nhất 200 GB. Không dùng ổ USB.
- Tạo hai thư mục cạnh nhau trên cùng một ổ, ví dụ `D:\STALKER\Anomaly` và `D:\STALKER\GAMMA`. Không đặt trong Desktop, Documents, OneDrive hay Program Files.
- Thêm hai thư mục đó vào phần loại trừ của phần mềm diệt virus.
- Cài [7-Zip](https://7-zip.org), [.NET Framework 3.5](https://www.microsoft.com/en-us/download/details.aspx?id=21), [DirectX](https://www.microsoft.com/en-US/download/details.aspx?id=35) và [Visual C++ x64](https://aka.ms/vc14/vc_redist.x64.exe).

**Cài game**

1. Tải [Anomaly 1.5.3](https://www.moddb.com/mods/stalker-anomaly/downloads/stalker-anomaly-153) (9 GB), giải nén bằng 7-Zip vào thư mục `Anomaly`. Chạy `AnomalyLauncher.exe`, bấm **Play** tới màn hình chính rồi thoát.
2. Tải `GAMMA RC3.7z` (11 GB) ở một trong các link của hướng dẫn chính thức, giải nén vào thư mục `GAMMA`.
3. Mở `GAMMA\.Grok's Modpack Installer\G.A.M.M.A. Launcher.exe`, bấm **First Install Initialization** (chỉ một lần). Mod Organizer hỏi thì chọn thư mục `Anomaly`, rồi đóng nó lại.
4. Bấm **Install / Update GAMMA** và chờ tới khi hiện "Installation finished". Bước này lâu nhất. Tải từ ModDB hay bị chặn thì bật VPN rồi bấm lại.

**Chơi cùng nhóm**

5. Cài Anh Em Zone Launcher ở trên, chọn thư mục `GAMMA`, vào **Đồng bộ**, bấm **Lấy list**. Mod tự thêm, xrRazom và cài đặt MCM đi kèm list nếu người đẩy có gửi.
6. Mở Steam, rồi bấm **Chơi** trong app. Từ đây không cần mở Mod Organizer hay GAMMA Launcher nữa.

## App làm gì

- **Chơi:** một nút, nạp mod bằng [usvfs](https://github.com/ModOrganizer2/usvfs), giữ nguyên thư mục của Mod Organizer 2.
- **Mod:** kéo file zip, 7z, rar vào là cài (có FOMOD), kéo để sắp thứ tự, mọi thay đổi đều hoàn tác được.
- **Đồng bộ:** đẩy và lấy list mod, file mod tự thêm, cài đặt MCM và save qua một repo GitHub chung.
- **Cập nhật từ một chỗ:** G.A.M.M.A., [xrRazom](https://github.com/Riabkov/xray-monolith-xrRazom) và chính app.

App không kèm file nào của game hay của mod. Cảnh trong app lấy từ bản game đã cài trên máy.

## Cho người phát triển

Cần Node 24 và Rust `1.100.1-x86_64-pc-windows-gnu` (kèm MinGW-w64).

```powershell
npm ci
npm run dev          # giao diện với dữ liệu giả, trong trình duyệt
npm test
cargo test -p aez-core
npx tauri build      # bộ cài ở target/release/bundle/nsis
```

**Phát hành bản mới:** tăng `version` trong `Cargo.toml`, thêm mục cùng số vào `CHANGELOG.md`, push `main`. GitHub tự kiểm, cài thử, ký và phát hành; app của mọi người tự báo. Push mà không tăng số thì chỉ kiểm.

- Yêu cầu: [docs/URD.md](docs/URD.md)
- Kế hoạch và luật quyết định: [docs/PLANNING.md](docs/PLANNING.md)
- Dữ kiện kỹ thuật: [docs/NOTES.md](docs/NOTES.md)
- Giao diện: [docs/design/concept.md](docs/design/concept.md)
