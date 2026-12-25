//! Stage 0 question: can a page in a window of ours download into a folder we choose, with no save dialog?
//! `cargo run -p aez-launcher --example download -- <page> <folder>` prints what happened and ends.
use std::path::PathBuf;
use std::time::Instant;
use tauri::webview::DownloadEvent;
use tauri::{WebviewUrl, WebviewWindowBuilder};

fn main() {
    let mut args = std::env::args().skip(1);
    let page = args.next().expect("page").parse().expect("an address");
    let folder = PathBuf::from(args.next().expect("folder"));
    tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();
            let started = Instant::now();
            WebviewWindowBuilder::new(app, "download", WebviewUrl::External(page))
                .title("Download test")
                .on_download(move |_, event| {
                    match event {
                        DownloadEvent::Requested { url, destination } => {
                            println!("requested {url} suggested {}", destination.display());
                            let name = destination.file_name().map_or_else(|| "file.bin".into(), |n| n.to_os_string());
                            *destination = folder.join(name);
                        }
                        DownloadEvent::Finished { path, success, .. } => {
                            println!("finished {success} {path:?} after {} ms", started.elapsed().as_millis());
                            handle.exit(0);
                        }
                        _ => {}
                    }
                    true
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the test window should open");
}
