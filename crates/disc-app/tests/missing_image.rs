//! Without a usable disk image the game says which path it tried and exits,
//! before any window or sound device is opened.

use std::process::Command;

/// Run the game on `image` and check that it gives up, naming it.
fn refuses(image: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_disc-app"))
        .env("DISCR_DSC", image)
        // No window can open: a regression fails here instead of waiting.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the game runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{image}: {stderr}");
    assert!(stderr.contains(image), "{image}: {stderr}");
}

#[test]
fn a_missing_image_is_reported_with_its_path() {
    refuses("/nonexistent/disc/DSC");
}

#[test]
fn a_file_that_is_no_disk_image_is_reported_with_its_path() {
    refuses(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
}

#[test]
fn a_cut_image_is_reported_with_its_path() {
    let whole = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/disch/DSC"
    ))
    .expect("the tracked image");
    let cut = concat!(env!("CARGO_TARGET_TMPDIR"), "/DSC.cut");
    std::fs::write(cut, &whole[..whole.len() / 2]).expect("write the cut image");
    refuses(cut);
    std::fs::remove_file(cut).expect("remove the cut image");
}
