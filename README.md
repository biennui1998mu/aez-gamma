# Anh Em Zone Launcher

App Windows để chơi STALKER Anomaly + G.A.M.M.A. cùng nhóm bạn, thay cho cửa sổ Mod Organizer 2 và GAMMA Launcher.

## Tải về

**[Tải Anh-Em-Zone-Setup.exe](https://github.com/biennui1998mu/aez-gamma/releases/latest/download/Anh-Em-Zone-Setup.exe)** (khoảng 2,5 MB, Windows 10 hoặc 11)

1. Chạy file vừa tải. Windows hiện "Windows protected your PC" thì bấm **More info**, rồi **Run anyway**: bộ cài chưa mua chứng chỉ của Microsoft nên máy nào cũng hỏi lần đầu.
2. Mở app:
   - **Đã có GAMMA:** app tự tìm ở các chỗ quen thuộc. Không thấy thì bấm **Đã có GAMMA** và chỉ tới thư mục GAMMA (chỗ có file `ModOrganizer.exe`). Chơi được ngay, app không đổi gì trong đó.
   - **Chưa có gì:** bấm **Cài từ đầu**, rồi **Cài**. App tải và cài hết: Anomaly, GAMMA, Mod Organizer và các thư viện của Windows.
3. Mở **Đồng bộ**, bấm **Lấy list** ở người bạn muốn chơi cùng, mở Steam, rồi quay lại bấm **Chơi**.

Không cần tài khoản GitHub: chỉ người đẩy list mới cần. Có bản mới thì app tự bật thông báo, bấm **Cập nhật** là xong.

## Cài từ đầu

Game miễn phí, không cần mua STALKER.

- Ổ cứng trong máy cần trống 150 GB. Tải khoảng 46 GB, nên mất vài giờ.
- Gần hết mod nằm ở ModDB. App mở một cửa sổ ModDB và tự tải từng file; trang hỏi có phải người không thì bạn tích vào. Nhà mạng chặn ModDB thì bật VPN trước.
- Dừng, tắt app hay mất điện đều được: mở lại, bấm **Cài tiếp**.
- Đã tải sẵn `Anomaly-1.5.3-Full.2.7z`, hoặc đã có thư mục Anomaly sạch: chỉ cho app ở hàng Anomaly, hay kéo vào cửa sổ.
- Mới giải nén `GAMMA RC3.7z` mà chưa cài mod: bấm **Đã có GAMMA**, chỉ tới thư mục đó, app cài nốt.
- Phần mềm diệt virus làm chậm hoặc xóa nhầm file thì tự thêm thư mục cài vào phần loại trừ. App không tự làm việc này.

Muốn tự cài bằng tay thì theo [hướng dẫn chính thức của G.A.M.M.A.](https://github.com/Grokitach/Stalker_GAMMA/wiki/Installing-GAMMA), xong chỉ thư mục `GAMMA` cho app.

## App làm gì

- **Cài từ đầu:** tải mọi thứ từ trang của chính tác giả, kiểm mã từng file rồi mới dùng.
- **Chơi:** một nút, nạp mod bằng [usvfs](https://github.com/ModOrganizer2/usvfs), giữ nguyên thư mục của Mod Organizer 2.
- **Mod:** kéo file zip, 7z, rar vào là cài (có FOMOD), kéo để sắp thứ tự, mọi thay đổi đều hoàn tác được.
- **Đồng bộ:** đẩy và lấy list mod, file mod tự thêm, cài đặt MCM và save qua một repo GitHub chung.
- **Cập nhật từ một chỗ:** G.A.M.M.A., [xrRazom](https://github.com/Riabkov/xray-monolith-xrRazom) và chính app.

App có tiếng Việt và tiếng Anh, đổi trong Cài đặt.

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

**Chữ trong app:** viết tiếng Việt ngay trong mã, chữ ở giao diện bọc bằng `t`, rồi thêm bản dịch vào `src/lang/en.ts`. Thiếu bản dịch nào thì `npm test` chỉ ra câu đó.

- Yêu cầu: [docs/URD.md](docs/URD.md)
- Kế hoạch và luật quyết định: [docs/PLANNING.md](docs/PLANNING.md)
- Dữ kiện kỹ thuật: [docs/NOTES.md](docs/NOTES.md)
- Giao diện: [docs/design/concept.md](docs/design/concept.md)

Mã nguồn theo [GPL-3.0](LICENSE).
