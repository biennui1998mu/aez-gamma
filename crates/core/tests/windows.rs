//! Changes the PC it runs on, so it only runs where that does no harm: on GitHub, by hand.
#![cfg(windows)]
use aez_core::job::{Event, Job};
use aez_core::setup::{missing_in_windows, Order, WindowsPart};
use std::sync::atomic::AtomicBool;

#[test]
#[ignore = "installs parts of Windows"]
fn installs_the_parts_from_microsoft() {
    assert!(std::env::var_os("GITHUB_ACTIONS").is_some(), "only on a PC that is thrown away afterwards");
    let tmp = tempfile::tempdir().unwrap();
    let inst = Order::in_folder(tmp.path()).instance();
    let stop = AtomicBool::new(false);
    let send = |e: Event| if let Event::Log { text, again: false, .. } = e { eprintln!("{text}") };
    let job = Job::new(&stop, &send);
    eprintln!("missing before: {:?}", missing_in_windows());
    for part in [WindowsPart::VisualC, WindowsPart::DirectX] {
        part.install(tmp.path(), &inst, &job).unwrap();
    }
    assert_eq!(missing_in_windows(), []);
}
