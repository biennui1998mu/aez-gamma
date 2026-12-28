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

## Cập nhật GAMMA (kiểm 26/12/2026)

- **GAMMA ra bản mới bằng commit, không bằng số phiên bản:** file `version` đứng ở 920 từ 02/2025, còn `Grokitach/Stalker_GAMMA` vẫn có commit mới (mới nhất lúc kiểm: `91ad391`, 17/12/2026). App ghi bản đang cài bằng ngày và mã commit.
- Ba clone ở `.Grok's Modpack Installer\resources` là gốc để so: `Stalker_GAMMA`, `gamma_large_files_v2`, `teivaz_anomaly_gunslinger`. File trong clone là CRLF (autocrlf), nên so phải bỏ CR. Thứ tự đè: large files < teivaz (mod 312) < `modpack_addons`.
- Danh sách tải có md5: `https://stalker-gamma.com/api/client/v1/mods/list`, giống hệt `mods.txt` đã cài.
- App nhớ commit đã lắp ở `.aez\gamma.json`. GAMMA Launcher chạy sau app thì HEAD của clone đổi, khi đó lấy HEAD làm chuẩn.
- Kiểm với bản cài thật, chỉ đọc: giải nén lại 307 file trong `downloads` bằng code của app thì không thiếu file nào so với thư mục mod; giả bản đang cài là 12/09/2026 thì app tính ra 6 mod mới, 2 mod đổi, 240 file lẻ, giữ 19 file (exe xrRazom, MCM), hết 5 giây.
- **Số thứ tự đổi khi nhóm GAMMA chèn một dòng.** Tên thư mục có số, nên app đổi tên thư mục, dời file đè trong clone theo số mới, và bỏ dòng số cũ. Tải hụt mod vừa đổi số thì giữ thư mục số cũ, vẫn bật.
- 85 dòng ModDB dùng chung 28 file; mỗi file chỉ tải một lần. 12 dòng ghi cùng một địa chỉ giữ chỗ (`/addons/start/222467`), nên không được nhận dạng mod chỉ bằng địa chỉ.
- `appdata\shaders_cache` xóa sau khi cập nhật và sau khi hoàn tác cập nhật; không nằm trong phần hoàn tác, vì game tạo lại ngay lần mở sau.
- GAMMA có kèm `modpack_patches/appdata/user.ltx` của họ và thỉnh thoảng đổi nó. App chỉ chép file đó lúc cài từ đầu (file cũ cất vào `.aez\trash\goc`), không chép khi cập nhật. Gói xrRazom chỉ được ghi vào `bin`, `gamedata`, `db`; có thứ khác thì app không nhận.
- Vài thư mục mod ghi trong danh sách của GAMMA không có trong file nén (tác giả đổi file); bộ cài gốc bỏ qua, app cũng vậy.
- **ModDB trong cửa sổ app: được.** Trang `/addons/start/<id>` tự tải sau vài giây, thử với 2 mod thật, đúng md5, không hiện ô hỏi người. `curl` vào thẳng trang đó thì bị 403.
- Mạng chặn ModDB theo tên miền thì app hỏi địa chỉ ở 1.1.1.1 và mở cửa sổ ModDB bằng địa chỉ đó; chặn kiểu khác thì báo bật VPN. **Chưa thử được cảnh bị chặn thật:** lúc làm, mạng ở đây vào thẳng được.

## Cài từ đầu (kiểm 28/12/2026)

- **Không cần gói `GAMMA RC3.7z`.** Trong đó chỉ có Mod Organizer 2.5.2, ba clone của GAMMA và công cụ. `ModOrganizer.exe`, `usvfs_x64.dll`, `usvfs_proxy_x64.exe` trên GitHub giống từng byte bản của GAMMA. Kho GAMMA giờ không còn thư mục `profiles_files`.
- **Tải kho GAMMA từng phần:** clone chỉ có tên file (`--depth=1 --filter=blob:none`, dưới 1 MB cho cả ba kho), rồi `git fetch --stdin` 250 file một lần. Đứt mạng chỉ mất phần đang tải. `cat-file --batch-check` với `GIT_NO_LAZY_FETCH=1` cho biết file nào còn thiếu. Mọi lần `write_out` trên clone kiểu này phải gọi `bring` trước.
- **`meta.ini` ghi sau cùng** trong mỗi mod, nên có nó là mod đã xong. Mất điện thì file ghi trong hai phút cuối có thể rỗng dù có tên: file `.aez\setup\running` còn sót lại thì app làm lại các mod xong trong hai phút cuối, theo giờ ghi trong `ours.txt`.
- **`profiles\G.A.M.M.A\modlist.txt` ghi cuối cùng,** là dấu "đã cài xong". Chưa có file này thì `Instance::open` từ chối.
- **Anomaly đang chơi so với bản gốc:** `tools\checksums.md5` có 85 dòng. Trên máy đã chơi, file `db` khớp hết; khác là `fsgame.ltx`, 8 file `bin\AnomalyDX*.exe`, `bin\soft_oal.dll`. Nên chỉ xét các file `db`. GAMMA đặt 201 file vào `gamedata` của game.
- **File chữ trong kho GAMMA là LF, GAMMA Launcher ghi ra CRLF** (Git `autocrlf=true`). App tự đổi theo đúng luật của Git (`hash::for_windows`), để config giống từng byte với người cài bằng GAMMA Launcher.
- **`bin\dxgi.dll`, `bin\d3d9.dll` (ReShade) có trong kho nhưng app không đặt vào game:** GAMMA Launcher xóa hai file này, máy anh Sơn cũng không có.
- **`mods.txt` thật có dòng lạ:** ba dòng ghi thư mục bắt đầu bằng `\` (207, 282, 340), một dòng dùng dấu cách thay tab trước mã md5 (282). Mod 456 "FDDA Redone Fixes" là file nén chỉ có thư mục rỗng (147 byte), GAMMA để tắt; app coi là đã cài, không báo thiếu.
- **Dòng ghi cả thư mục cha lẫn thư mục con bên trong** (140, 145, 207, 277, 356, 188, 423, 491): GAMMA Launcher chuyển cả thư mục cha đi nên không còn thấy thư mục con, bản vá trong đó không được cài. App làm y như vậy. Đã đối chiếu với bản GAMMA Launcher cài ngày 25/12/2026.
- **Hai thư mục có cùng một file:** thư mục sau đè, trừ khi hai file cùng kích thước và cùng giờ sửa. GAMMA Launcher chép bằng Robocopy, gặp vậy thì coi là một file và bỏ qua. Trúng 7 file súng của mod 71 (AK-101 bắn 650 thay vì 600) và 1 hình của mod 184. App làm y như vậy.
- **Diễn tập với file thật (28/12/2026):** máy coi như không có Git và 7-Zip, file mod lấy từ bản đã tải sẵn, có một lần tắt ngang giữa chừng. Công cụ 21 giây, giải nén Anomaly khoảng 5 phút, kho GAMMA khoảng 10 phút, giải nén 483 mod khoảng 14 phút. So với bản do GAMMA Launcher cài: 789 mod chung, 102.906 file; 761 mod giống từng byte, 26 mod chỉ thiếu file cũ mà GAMMA đã bỏ, 2 mod khác do người chơi chỉnh hoặc còn sót file cũ. Hai mod cuối do chính app tải từ ModDB thật: khoảng 10 giây một mod, không gặp trang xác minh. Chưa diễn tập: tải cả danh sách từ ModDB (384 trang), lúc đó trang có thể hỏi xác minh.
- ModDB chỉ đưa file Anomaly qua trang `/downloads/start/277404`, có Cloudflare, không tải nối được.
- Máy Windows cần thêm `vcruntime140_1`, `msvcp140`, `concrt140` (Visual C++) và `d3dx9_43`, `d3dx11_43`, `D3DCompiler_43` (DirectX June 2010). Link của Microsoft không có mã cố định, nên app kiểm chữ ký số. Đã cài thử cả hai trên máy Windows sạch của GitHub (`thu-windows.yml`): máy đó thiếu DirectX, cài xong thì đủ.
- `GIT_NO_LAZY_FETCH` chỉ có từ Git 2.45. Bản kèm trong GAMMA RC3 là 2.43.

## Đồng bộ qua GitHub

- Repo: `nguoi-choi/<tên GitHub>/{list.json, files.txt, modlist.txt, mcm.ltx, save/, mods/<mod>/...}`. Đang đẩy dở thì file nằm ở `dang-tai/<mã>`, xong mới thay cả thư mục trong một commit, nên list cũ luôn lấy được.
- GitHub giới hạn: file dưới 100 MB, mỗi lần push dưới 2 GB (app chia 700 MB), nên giữ repo dưới 10 GB. Lịch sử giữ mọi bản cũ, nên repo chỉ to thêm.
- Đăng nhập bằng Git Credential Manager (trình duyệt). App không giữ mật khẩu hay token.
- Commit ghi địa chỉ `noreply` của GitHub, không ghi email thật. `meta.ini` được bỏ đường dẫn máy trước khi đẩy.
- Mod tự thêm đang bật của anh Sơn: 35 mod, khoảng 13,8 GB.
- **Trong `mods/` không bao giờ đẩy, cũng không nhận:** `appdata/` (save, cài đặt, ảnh chụp), `bin/`, `axr_options.ltx` (MCM), `user.ltx`, file save, chương trình, thư mục bắt đầu bằng dấu chấm. Repo đang công khai và lịch sử không xóa được, nên thêm loại file mới vào danh sách đẩy thì phải diễn tập với một repo riêng trước (`repo` trong `settings.json`) và đọc `files.txt`.
- Máy không có mod đang nằm trên GitHub của cùng tài khoản thì app hỏi trước khi bỏ chúng (máy mới cài lại, máy bạn).
- Người lấy list: mod của mình không có trong list thì tắt, không xóa.
- **Phần đi kèm (từ 0.3.0)**, mỗi phần một công tắc lúc đẩy và lúc lấy:
  - **xrRazom:** `list.json` chỉ ghi tên bản phát hành, mã sha256 và số Steam. Máy lấy list tải `*-Slim.zip` từ `Riabkov/xray-monolith-xrRazom`, sha256 phải khớp cả với trang tác giả lẫn list, rồi chỉ thay file khác trong thư mục game. Nhận ra bản đang cài bằng cách đọc bảng mục lục ở cuối file zip trên GitHub (400 KB, không tải cả file) và so CRC32 của mọi `.exe`, `.dll` trong `bin/`. Bản tự build thì app nói ra và không ghi.
  - **MCM:** file `axr_options.ltx` mà game đang đọc thật (overwrite trước, rồi mod thắng). Lúc lấy thì thay đúng file sẽ thắng theo list mới. Hoàn tác được.
  - **Save:** 5 save mới nhất (`.scop`, kèm `.scoc` và `.dds`). Chỉ thêm, không bao giờ đè; trùng tên thì thêm ` - <người đẩy>`. Save nằm ngoài phần hoàn tác, vì game có thể đã ghi tiếp vào đó.
  - File `.scoc` có chứa Steam ID của người chơi. Repo công khai thì ai cũng đọc được, nên hộp thoại phải nói rõ.
  - App ghi ở `.aez/sync/seen.txt` máy này đã đẩy và đã lấy những save, MCM nào. Nhờ đó máy thứ hai hỏi trước khi thay thứ máy kia đẩy, và save của bạn bè lấy về không bị đẩy lại như của mình.
  - Mã Steam ghi vào list là mã game chạy thật (công tắc Spacewar trước, rồi mới tới `steam_appid.txt`).
- **Giới hạn của "không chạy mã người khác":** đúng với chương trình Windows. File `.script` (Lua) trong mod vẫn chạy trong game như mọi mod, nên chỉ mời vào repo người mình tin.
- Hoàn tác dừng lại, không đổi gì, nếu thiếu một file nó cần (ví dụ phần mềm diệt virus đã cách ly một exe). App nói tên file thiếu.
- App 0.2.0 vẫn lấy được list có phần đi kèm: nó bỏ qua phần không biết.

## Cập nhật từ một chỗ (từ 0.4.0)

Luật quyết định nằm ở `PLANNING.md`, mục "Cập nhật mọi thứ từ một chỗ".

- **GAMMA Launcher:** app đã hỏi đúng những nguồn mà launcher đó hỏi. Bản mới của chính launcher thì app chỉ báo và mở trang: file của nó chỉ phát qua Mega, Mediafire, Discord, không có mã kiểm, nên không tự tải.
- **xrRazom 1.6** thêm "Grass fix for GAMMA": tác giả dặn phải cập nhật GAMMA trước, nếu không game văng lúc tải. App luôn làm GAMMA trước xrRazom.
- **Mod tự thêm không kiểm được bản mới:** 30 trong 34 mod không ghi tải từ đâu. Chúng đi theo list.
- **GitHub cho mỗi địa chỉ mạng hỏi 60 lần một giờ.** Mỗi lần mở app tốn 1 lần, xem kỹ tốn thêm vài lần. Hết lượt thì app nói rõ và chờ. Diễn tập nhiều lần liên tiếp cũng hết lượt.
- **App tự cập nhật (từ 0.5.0):** hỏi `app.json` và `app.json.sig` ở bản phát hành mới nhất của `aez-gamma`. Chữ ký phải khớp khóa công khai trong `crates/core/src/app.rs`, số bản phải cao hơn, bộ cài phải đúng sha256.
- **Khóa ký** ở máy của người phát hành và ở secret `AEZ_APP_KEY` của repo, không bao giờ nằm trong Git. Mất khóa thì mọi người phải cài tay một lần; lộ khóa thì người khác ký được bản giả. Ai push được `main` cũng dùng được secret, nên chỉ mời người mình tin.
- **Phát hành:** xem `README.md`. Làm tay khi cần: `node scripts/publish.mjs` để xem trước, thêm `--send` để phát hành. Script tự kiểm chữ ký với khóa trong app trước khi gửi.
- **Phát hành hỏng:** không xóa rồi dùng lại số cũ; tăng số và phát hành bản sửa. App không bao giờ nhận số thấp hơn.
- **`app.json` chỉ được thêm mục, không đổi tên hay bỏ mục:** app đã cài trên máy người chơi vẫn đọc theo kiểu cũ.
- Biến môi trường `AEZ_RELEASES` cho app hỏi bản mới ở chỗ khác, để diễn tập. Chữ ký vẫn phải đúng.
- Diễn tập với `settings.json` không ghi `root` thì app tự tìm ra bản GAMMA thật trên máy. Luôn ghi `root` trỏ vào bản giả.
- `scripts/try-setup.mjs` cài app thật nên chỉ chạy trên máy của GitHub.
- Máy phát triển dùng Rust bản GNU: file exe không cần gói Visual C++. GitHub Actions dùng cùng bản đó.
- App 0.4.0 trở xuống không biết chỗ phát hành này: ai đang dùng thì cài đè 0.5.0 bằng tay một lần.

## Ảnh và mô tả của mod (kiểm 28/12/2026)

- Trong 864 thư mục ở máy anh Sơn: 157 có mô tả đọc được, 62 có ảnh, 487 có trang gốc, 510 còn file nén gốc. Đọc một mod mất nhiều nhất 5 ms.
- App thật đọc README của 32 kho GitHub: gần hết có mô tả. Ảnh kiểu `github.com/user-attachments` bị GitHub chuyển sang `github-production-user-asset-6210df.s3.amazonaws.com`, nên tên đó phải có trong CSP. Trang giả (`npm run dev`) không có CSP của app, phải thử bằng app thật mới thấy.
- ModDB: cả trình duyệt cũng phải qua bước xác minh người, nên app chỉ mở trang chứ không đọc.

## Cảnh sống (từ 0.4.0)

- Đo trên máy anh Sơn, app đóng gói, cửa sổ 1120 × 740: màn Chơi đang được chọn 0,7% GPU và 10% một nhân CPU; mở PDA hoặc chuyển sang cửa sổ khác thì 0%.
- Pane trình duyệt đang ẩn thì hoạt ảnh đứng giữa chừng, chụp ra ảnh tối. Chụp bằng Edge `--headless=new` với `Emulation.setFocusEmulationEnabled`, hoặc app thật qua cổng gỡ lỗi.

## Kết quả giai đoạn 0 (26/12/2026)

1. **Nạp mod bằng usvfs từ Rust: được.** Nạp 624 mod thật rồi mở chương trình thử (`crates/probe`) hết 2,1 giây, Kaspersky đang chạy trên máy anh Sơn không chặn. File game ghi ra rơi vào `overwrite` và `appdata`, giống MO2. **Mở game thật bằng app: được** (anh Sơn cho phép, 26/12/2026): vào menu chính GAMMA 0.9.5.1 với xrRazom v1.5, `FS: 116798 files cached 73 archives`, không lỗi nặng, thoát sạch, `modlist.txt` không đổi. Log qua MO2 lúc 22:21 ngày 25/12 là 111.698 file; phần tăng đến từ GIMP 461, SSS 190, Atmospherics 290 cài lại sau đó. Chưa chơi vào màn, chưa thử co-op.
2. **Tải trong cửa sổ web của app: được.** Trang giả có nút tải, trang chờ, chuyển hướng: file 30 MB vào đúng thư mục chỉ định, giống từng byte, không hiện hộp lưu (`src-tauri/examples/download.rs`). Chưa thử với ModDB thật.
3. **Danh sách 858 dòng: mượt.** Trong cửa sổ thật với bản cài thật, cuộn nhanh 240 khung: giữa 4,2 ms, tối đa 5,3 ms. Mở app tới lúc thấy danh sách: 1,8 giây (bản debug).

**Kho Git của app là kho trần:** máy đặt `safe.bareRepository=explicit` (Terminal của Claude, hoặc người dùng tự đặt) thì Git coi như không có kho và báo `not in a git directory`. App luôn truyền `-c safe.bareRepository=all`.

**Cửa sổ và game tách nhau:** đóng app khi game đang chạy thì game vẫn chạy; mở lại app thấy "Game đang chạy" và mở khóa khi game thoát.

## Cách kiểm app

- Giao diện trong trình duyệt với dữ liệu giả: `npm run dev`, thêm `?trouble`, `?none`, `?mo2`, `?recovered`, `?signedout`, `?uninvited`, `?nobody`, `?offline`, `?blocked`, `?left`, `?slow`, `?fresh`, `?newapp`, `?newlist`, `?noinstaller`, `?unsure`, `?noscene` vào địa chỉ. Ảnh nền giả ở `sandbox/scene0.jpg`, tạo bằng test `views` trong `crates/core/tests/real.rs`. `window.drop({kind:"drop",paths:["ask"]})` giả việc thả file (`simple`, `parts`, `ask`, `bad`).
- App thật: đặt `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` rồi điều khiển qua cổng đó. Thư mục đang chọn nằm ở `%APPDATA%\vn.anhemzone.launcher\settings.json`; trỏ nó vào bản GAMMA giả khi thử thao tác ghi. Thêm `repo` (thư mục của một repo git trần) và `list` (file danh sách tải) để thử đồng bộ và cập nhật mà không đụng GitHub.
- `crates/probe` chép thành `bin\AnomalyDX11AVX.exe` thì đóng vai game, tự chạy 14 giây và ghi `report.txt`.

## Bài học từ review (26/12/2026)

- Mọi thao tác ghi bắt đầu bằng `Store::prepare()`: trả lại việc bị tắt giữa chừng trước, rồi mới tính toán. Tính trước rồi mới trả lại sẽ ghi ra danh sách sai.
- Nhật ký **đọc không được** khác với **không có**. File bị khóa thì chờ rồi báo lỗi, không mở tiếp như máy mới.
- Git giao việc tải và đăng nhập cho chương trình con; dừng thì phải dừng cả nhóm (Job Object trong `job.rs`), nếu không nút Dừng treo tới khi chương trình con tự thoát.
- Chương trình đang tắt thì Windows không cho biết đường dẫn, nên app coi một Mod Organizer đang tắt là của mình. Vì vậy trong `flow.rs`, test mở `ModOrganizer.exe` giả phải dùng `World::alone()`.
- File đang bị trình diệt virus đọc thì Windows báo mã 32, không phải "từ chối"; đổi tên phải chờ cả hai loại.
- Đưa lại không được thì **không xóa** `.aez\ready`: trong đó có thể đang là thư mục mod của người chơi.
- Không ghi được nhật ký ở bước cuối thì trả mọi thứ về cũ, để chữ "chưa làm được" luôn đúng.
- Từ lúc bấm Chơi tới lúc game hiện (đo 1,3 giây với 624 mod) chưa có tiến trình game, nên phải tự nhớ cờ `running` để khóa thao tác ghi.

## Quy tắc riêng

- `G:\Anomaly`, `G:\GAMMA`, `G:\Download` chỉ đọc cho tới khi anh Sơn cho phép.
- Mã của app ở `biennui1998mu/aez-gamma`, nhánh `main`, công khai (anh Sơn cho đẩy, 28/12/2026). Không đưa khóa, email thật hay file của game vào đó. Đẩy mod và list lên `biennui1998mu/gamma-mods` thì anh Sơn đã đồng ý (26/12/2026).

## So config với máy host (26/12/2026)

- So file config thắng cuối của máy anh Sơn với `host_configs.tsv` (gói kiểm co-op tối 25/12): từ 120 file lệch còn 26. 3DSS 410 lệch 6 file (máy này 5.07, đúng bản trong `mods.txt` của GAMMA; báo cáo host ghi 5.06), Atmospherics 290 lệch 17, MCM `axr_options.ltx` 1, D.O.G.M.A 2.
- Mã config của xrRazom: máy này `32672c01` (1.388 file), host `3a8f4f7c` (1.389 file). File host có mà máy này không có: `mod_system_z_3dss_utlf_configs.ltx` (3DSS).
- Chưa biết xrRazom có tính nhóm thời tiết, MCM và `ui`/`text` vào mã config hay không; phải biết trước khi làm phần kiểm co-op.
