use super::*;
use std::fs;

fn discard() -> Action {
    Action::Discard {
        confirm_recorded: true,
        delete_owned_resources: true,
    }
}
fn rename(target: &str) -> Action {
    Action::Rename {
        target: target.into(),
        confirm_recorded_report: false,
        confirm_recorded_candidate: false,
    }
}
fn setup() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("investigations");
    fs::create_dir_all(c.join("_resources/261106-old/nested")).unwrap();
    fs::write(c.join("_resources/261106-old/nested/file.txt"), b"evidence").unwrap();
    (dir, c)
}
#[cfg(unix)]
#[test]
fn unsafe_owner_members_block_discard_and_rename_without_writes() {
    use std::os::unix::fs::symlink;
    for illegal in [false, true] {
        for action in [discard(), rename("new")] {
            let (dir, c) = setup();
            let text = report("261106-old", true);
            fs::write(c.join("_candidate.old"), &text).unwrap();
            let unsafe_path =
                c.join("_resources/261106-old")
                    .join(if illegal { "bad%name" } else { "link" });
            if illegal {
                fs::write(&unsafe_path, b"unsafe").unwrap();
            } else {
                symlink("nested/file.txt", &unsafe_path).unwrap();
            }
            let out = run(dir.path(), &mut op(action));
            assert!(!out.committed, "{:?}", out.errors);
            assert!(!out.errors.is_empty());
            assert_eq!(fs::read_to_string(c.join("_candidate.old")).unwrap(), text);
            assert!(fs::symlink_metadata(&unsafe_path).is_ok());
            assert_eq!(
                fs::read(c.join("_resources/261106-old/nested/file.txt")).unwrap(),
                b"evidence"
            );
            assert!(!c.join("_candidate.new").exists());
        }
    }
}
