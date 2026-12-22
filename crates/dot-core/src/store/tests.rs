use super::*;
use crate::employee::Employee;
use std::io::Write;

fn notice(text: &str) -> Entry {
    Entry::Notice { text: text.into() }
}
fn ssuk() -> EmployeeId {
    EmployeeId::new("ssuk").unwrap()
}

#[test]
fn company_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("floor")).unwrap();
    let c = CompanyFile {
        name: "도토리상점".into(),
        folder: r"D:\work\dotori".into(),
        notes: "테스트를 먼저 쓸 것".into(),
        hook_port: Some(4100),
        employees: vec![Employee::new(ssuk(), "쑥".into(), "개발자".into())],
        ..CompanyFile::default()
    };
    store.save(&c).unwrap();
    store.save(&c).unwrap();
    assert_eq!(store.load().unwrap(), c);
}

#[test]
fn missing_files_are_empty() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    assert_eq!(store.load().unwrap(), CompanyFile::default());
    assert_eq!(store.load().unwrap().version, 1);
    assert!(store.entries(&ssuk()).unwrap().is_empty());
}

#[test]
fn half_written_last_line() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    store.append(&ssuk(), &notice("하나")).unwrap();
    store.append(&ssuk(), &notice("둘")).unwrap();
    let path = dir.path().join("chats").join("ssuk.jsonl");
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    // 한글 글자 가운데에서 잘림
    f.write_all(&"{\"Notice\":{\"text\":\"셋".as_bytes()[..20])
        .unwrap();
    drop(f);
    assert_eq!(
        store.entries(&ssuk()).unwrap(),
        [notice("하나"), notice("둘")]
    );
    store.append(&ssuk(), &notice("넷")).unwrap();
    assert_eq!(
        store.entries(&ssuk()).unwrap(),
        [notice("하나"), notice("둘"), notice("넷")]
    );
}

#[test]
fn broken_company_file_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    let path = dir.path().join("company.json");
    for bad in ["{\"version\": 1, \"emp", "{\"version\": 99}"] {
        std::fs::write(&path, bad).unwrap();
        assert!(matches!(store.load(), Err(StoreError::Broken { path: p }) if p == path));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
    }
}
