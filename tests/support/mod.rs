//! Snapshot helper shared by the test crates.

use std::path::PathBuf;

/// Compare `actual` with `tests/snapshots/<name>.rs`. Run the tests with `UPDATE_SNAPSHOTS=1` to rewrite the files.
///
/// The snapshot files are also compiled as modules of the test crates, so a seeder that does not compile fails the
/// build before this comparison runs.
#[allow(dead_code)]
pub fn assert_snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.rs"));

    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, actual).expect("the snapshot should be writable");
        return;
    }
    let expected = std::fs::read_to_string(&path).expect("the snapshot should exist");
    assert_eq!(
        actual,
        expected,
        "{} differs; rerun with UPDATE_SNAPSHOTS=1 to accept the new output",
        path.display()
    );
}
