# Ghi nhớ: Anh Em Zone Launcher

## Dữ kiện đã kiểm trên máy anh Sơn (25/12/2026)

**Bản cài:** game `G:\Anomaly` (1.5.3, có sẵn `Anomaly-1.5.3-Full.2.7z`), GAMMA 920 và MO2 2.5.2 portable ở `G:\GAMMA` (có sẵn `GAMMA RC3.7z`), profile `G.A.M.M.A`, 624 mod bật.

**`profiles\G.A.M.M.A\modlist.txt`:** CRLF, không BOM, dòng đầu là chú thích. Ưu tiên cao nằm **trên**; giao diện MO2 hiện ngược lại. `+` bật, `-` tắt, tên kết thúc `_separator` là nhóm; trong file, dòng nhóm nằm **dưới** các mod của nó. MO2 đang mở sẽ ghi đè file này. Bản sao MO2 nhận: `modlist.txt.YYYY_MM_DD_HH_MM_SS`.

**Danh sách GAMMA:** `.Grok's Modpack Installer\mods.txt`, 501 dòng, tách bằng tab: link tải, thư mục cần lấy trong file nén (cách nhau `:`, `0` là gốc, chép lần lượt, sau đè trước), ` - tác giả`, tên, trang mod, tên file, md5. Số dòng là số mod. Thư mục mod: `<số>- <tên> - <tác giả>`. 441 link ModDB, 42 GitHub. 26 dòng thiếu cột md5 hoặc tên file (4–6 cột), 19 dòng một cột là nhóm.

**Bộ cài GAMMA làm theo thứ tự:** kéo git `Grokitach/Stalker_GAMMA` → tải và giải nén mod → `modpack_addons` đè lên `mods` (ví dụ 290 có script riêng phải giữ) → `gamma_large_files_v2` → `teivaz_anomaly_gunslinger` vào mod 312 → chép `profiles_files` và `modlist.txt` vào profile (**mất thứ tự người dùng**) → `modpack_patches` vào `G:\Anomaly` (**đè exe xrRazom**).

**Danh sách có chỗ sai sẵn:** 334 (Defended Lab X10) ghi tên thư mục không có trong file nén, nên ai cài cũng rỗng. Không được báo là lỗi máy người dùng.

**xrRazom:** từ chối vào phòng khi config lệch. Mã là CRC32 của file sau khi bỏ byte CR; chỉ tính một phần config. Suy từ log 25/12: có `items\weapons`, `mod_system_*`; không thấy `text`, `ui`, `environment`, `items\settings`, `axr_options.ltx`. Log ở `appdata\logs\xray_*.log`, dòng `cfg-diff`, in tối đa 60 dòng. File `bin\steam_appid.txt` = 480 để Steam hiện Spacewar.

**`usvfs_x64.dll` 0.5.6.1** xuất hàm C: `usvfsCreateParameters`, `usvfsCreateVFS`, `usvfsVirtualLinkDirectoryStatic`, `usvfsCreateProcessHooked`, `usvfsDisconnectVFS`... Game là 64-bit.

**ModDB:** có Cloudflare. Khi người dùng đã tick ô xác minh, trang `/addons/start/<id>` tự tải file. Trang mod ghi sẵn md5 và dung lượng.

**Build:** Rust 1.100.1 GNU ở `E:\ADE\tools\bin\rust`, Tauri 2.13 đã build ra bộ cài NSIS (dự án Gaming House, ghi chú `planning/projects/gaming-house/notes/desktop-rust.md`). File chạy bản GNU có hai manifest, phải xử lý trước khi phát hành.

**Dữ liệu thử có sẵn:** `D:\OneDrive\Desktop\AEZ_coop_check.zip` (danh sách mod, mã 7.068 file config và log của máy host).

## Quy tắc riêng

- `G:\Anomaly`, `G:\GAMMA`, `G:\Download` chỉ đọc cho tới khi anh Sơn cho phép.
- Không push, không tạo repo GitHub khi anh Sơn chưa đồng ý.
