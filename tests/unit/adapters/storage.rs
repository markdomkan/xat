use super::*;
use std::path::Path;

#[test]
fn another_folder_can_be_chosen() {
    let system = || Some(PathBuf::from("system"));
    assert_eq!(choose_dir(None, system()), Path::new("system/xat"));
    assert_eq!(
        choose_dir(Some("".into()), system()),
        Path::new("system/xat")
    );
    assert_eq!(choose_dir(Some("test".into()), system()), Path::new("test"));
}

#[test]
fn an_account_leaves_no_files_behind() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    for folder in ["media", "avatars"] {
        std::fs::create_dir(path(folder)).unwrap();
        std::fs::write(path(folder).join("a.jpg"), b"x").unwrap();
    }
    for file in ["chats.damaged-20260101-000000.json", "other.txt"] {
        std::fs::write(path(file), b"{}").unwrap();
    }
    // The one of another channel is inside, and stays.
    let other = Folder::new(path("other"));
    std::fs::write(other.media().join("b.jpg"), b"x").unwrap();
    Folder::new(dir.path().into()).clear();
    let mut left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    left.sort();
    assert_eq!(left, ["other", "other.txt"]);
    assert!(other.media().join("b.jpg").exists());
}

#[test]
fn file_names_have_no_special_characters() {
    assert_eq!(safe_name("a/b:c@d.jpg"), "a_b_c_d.jpg");
}
