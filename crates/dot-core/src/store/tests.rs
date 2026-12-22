use super::*;
use crate::employee::{Employee, Job};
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

/// 인사팀이 생기기 전의 파일.
fn old_file(dir: &std::path::Path, roles: &[&str]) {
    let employees: Vec<_> = roles.iter().enumerate().map(|(n, role)| {
        serde_json::json!({
            "id": format!("staff-{}", n + 1), "name": "쑥", "role": role,
            "session": "8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60", "has_talked": true, "hook_token": "a",
        })
    }).collect();
    let file = serde_json::json!({
        "version": 1, "hook_port": null, "name": "도토리상점", "folder": "D:/work", "notes": "",
        "employees": employees,
    });
    std::fs::write(dir.join("company.json"), file.to_string()).unwrap();
}

#[test]
fn old_employees_keep_their_faces() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    old_file(dir.path(), &["개발자", "조사원", "개발자"]);
    let looks: Vec<_> = store
        .load()
        .unwrap()
        .employees
        .iter()
        .map(|e| e.look())
        .collect();
    assert_eq!(looks, [0, 1, 2]);
}

/// 모델과 사고 수준을 고르기 전의 파일. 바꾸려던 도구가 적힌 직원도 있음.
#[test]
fn employees_saved_before_models_could_be_chosen_still_open() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    old_file(dir.path(), &["개발자", "조사원"]);
    let path = dir.path().join("company.json");
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    v["employees"][1]["next"] = serde_json::json!({"tool": "Codex", "model": null});
    fs::write(&path, v.to_string()).unwrap();
    let all = store.load().unwrap().employees;
    for e in &all {
        assert_eq!((&e.engine, &e.effort), (&None, &None));
    }
    let next = all[1].next.clone().unwrap();
    assert_eq!(next.tool, crate::tools::ToolId::Codex);
    assert_eq!((next.engine, next.effort), (None, None));
}

#[test]
fn every_role_has_a_job_even_in_an_old_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    old_file(dir.path(), &["결제 담당", "개발자", "결제 담당"]);
    let jobs = store.load().unwrap().jobs;
    let mine: Vec<_> = jobs.iter().filter(|j| j.name == "결제 담당").collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].text, "");
    assert_eq!(jobs[..jobs.len() - 1], Job::basics());
}

#[test]
fn removed_desk_leaves_the_chat() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    store.append(&ssuk(), &notice("하나")).unwrap();
    std::fs::create_dir_all(store.hook_dir(&ssuk())).unwrap();
    std::fs::write(store.hook_dir(&ssuk()).join("role.md"), "역할").unwrap();
    store.remove_desk(&ssuk()).unwrap();
    // 없는 것을 지워도 괜찮음
    store.remove_desk(&ssuk()).unwrap();
    assert!(!store.hook_dir(&ssuk()).exists());
    assert_eq!(store.entries(&ssuk()).unwrap(), [notice("하나")]);
}
