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

**Build:** Rust 1.100.1 GNU ở `E:\ADE\tools\bin\rust`, Tauri 2.13 đã build ra bộ cài NSIS (dự án Gaming House, ghi chú `planning/projects/gaming-house/notes/desktop-rust.md`). GCC tự nhét thêm một manifest; `src-tauri/build.rs` thay nó bằng một file rỗng cùng tên, nên file chạy còn đúng một manifest.

**Dữ liệu thử có sẵn:** `D:\OneDrive\Desktop\AEZ_coop_check.zip` (danh sách mod, mã 7.068 file config và log của máy host).

## Kết quả giai đoạn 0 (26/12/2026)

1. **Nạp mod bằng usvfs từ Rust: được.** Nạp 624 mod thật rồi mở chương trình thử (`crates/probe`) hết 2,1 giây, Kaspersky đang chạy trên máy anh Sơn không chặn. File game ghi ra rơi vào `overwrite` và `appdata`, giống MO2. **Mở game thật bằng app: được** (anh Sơn cho phép, 26/12/2026): vào menu chính GAMMA 0.9.5.1 với xrRazom v1.5, `FS: 116798 files cached 73 archives`, không lỗi nặng, thoát sạch, `modlist.txt` không đổi. Log qua MO2 lúc 22:21 ngày 25/12 là 111.698 file; phần tăng đến từ GIMP 461, SSS 190, Atmospherics 290 cài lại sau đó. Chưa chơi vào màn, chưa thử co-op.
2. **Tải trong cửa sổ web của app: được.** Trang giả có nút tải, trang chờ, chuyển hướng: file 30 MB vào đúng thư mục chỉ định, giống từng byte, không hiện hộp lưu (`src-tauri/examples/download.rs`). Chưa thử với ModDB thật.
3. **Danh sách 858 dòng: mượt.** Trong cửa sổ thật với bản cài thật, cuộn nhanh 240 khung: giữa 4,2 ms, tối đa 5,3 ms. Mở app tới lúc thấy danh sách: 1,8 giây (bản debug).

**Cửa sổ và game tách nhau:** đóng app khi game đang chạy thì game vẫn chạy; mở lại app thấy "Game đang chạy" và mở khóa khi game thoát.

## Cách kiểm app

- Giao diện trong trình duyệt với dữ liệu giả: `npm run dev`, thêm `?trouble`, `?none`, `?mo2`, `?recovered` vào địa chỉ. `window.drop({kind:"drop",paths:["ask"]})` giả việc thả file (`simple`, `parts`, `ask`, `bad`).
- App thật: đặt `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` rồi điều khiển qua cổng đó. Thư mục đang chọn nằm ở `%APPDATA%\vn.anhemzone.launcher\settings.json`; trỏ nó vào bản GAMMA giả khi thử thao tác ghi.
- `crates/probe` chép thành `bin\AnomalyDX11AVX.exe` thì đóng vai game, tự chạy 14 giây và ghi `report.txt`.

## Bài học từ review (26/12/2026)

- Mọi thao tác ghi bắt đầu bằng `Store::prepare()`: trả lại việc bị tắt giữa chừng trước, rồi mới tính toán. Tính trước rồi mới trả lại sẽ ghi ra danh sách sai.
- Nhật ký **đọc không được** khác với **không có**. File bị khóa thì chờ rồi báo lỗi, không mở tiếp như máy mới.
- Không ghi được nhật ký ở bước cuối thì trả mọi thứ về cũ, để chữ "chưa làm được" luôn đúng.
- Từ lúc bấm Chơi tới lúc game hiện (đo 1,3 giây với 624 mod) chưa có tiến trình game, nên phải tự nhớ cờ `running` để khóa thao tác ghi.

## Quy tắc riêng

- `G:\Anomaly`, `G:\GAMMA`, `G:\Download` chỉ đọc cho tới khi anh Sơn cho phép.
- Không push, không tạo repo GitHub khi anh Sơn chưa đồng ý.

## So config với máy host (26/12/2026)

- So file config thắng cuối của máy anh Sơn với `host_configs.tsv` (gói kiểm co-op tối 25/12): từ 120 file lệch còn 26. 3DSS 410 lệch 6 file (máy này 5.07, đúng bản trong `mods.txt` của GAMMA; báo cáo host ghi 5.06), Atmospherics 290 lệch 17, MCM `axr_options.ltx` 1, D.O.G.M.A 2.
- Mã config của xrRazom: máy này `32672c01` (1.388 file), host `3a8f4f7c` (1.389 file). File host có mà máy này không có: `mod_system_z_3dss_utlf_configs.ltx` (3DSS).
- Chưa biết xrRazom có tính nhóm thời tiết, MCM và `ui`/`text` vào mã config hay không; phải biết trước khi làm phần kiểm co-op.
