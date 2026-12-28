# Anh Em Zone Launcher

App Windows để chơi STALKER Anomaly + G.A.M.M.A. cùng nhóm bạn, thay cho cửa sổ Mod Organizer 2 và GAMMA Launcher.

- **Chơi:** một nút, nạp mod bằng [usvfs](https://github.com/ModOrganizer2/usvfs), giữ nguyên thư mục của Mod Organizer 2.
- **Mod:** kéo file zip, 7z, rar vào là cài (có FOMOD), kéo để sắp thứ tự, mọi thay đổi đều hoàn tác được.
- **Đồng bộ:** đẩy và lấy list mod, file mod tự thêm, cài đặt MCM và save qua một repo GitHub chung.
- **Cập nhật từ một chỗ:** G.A.M.M.A., [xrRazom](https://github.com/Riabkov/xray-monolith-xrRazom) và chính app.

App không kèm file nào của game hay của mod. Cảnh trong app lấy từ bản game đã cài trên máy.

## Chạy và đóng gói

Cần Node 24, Rust (MSVC) và WebView2.

```powershell
npm ci
npm run dev          # giao diện với dữ liệu giả, trong trình duyệt
npx vitest run
cargo test -p aez-core
npx tauri build      # bộ cài ở target/release/bundle/nsis
```

## Tài liệu

- Yêu cầu: [docs/URD.md](docs/URD.md)
- Kế hoạch và luật quyết định: [docs/PLANNING.md](docs/PLANNING.md)
- Dữ kiện kỹ thuật: [docs/NOTES.md](docs/NOTES.md)
- Giao diện: [docs/design/concept.md](docs/design/concept.md)
