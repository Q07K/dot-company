use super::*;

#[test]
fn id_rules() {
    assert_eq!(EmployeeId::new("ssuk").unwrap().terminal_name(), "dot-ssuk");
    assert!(EmployeeId::new(&"a".repeat(24)).is_some());
    for bad in ["쑥", "", "A", "a b", &"a".repeat(25)] {
        assert!(EmployeeId::new(bad).is_none(), "{bad}");
    }
    // 저장된 파일이 망가져도 규칙을 어긴 아이디는 들어오지 않음
    assert!(serde_json::from_str::<EmployeeId>("\"../x\"").is_err());
}

fn ssuk() -> Employee {
    let id = EmployeeId::new("ssuk").unwrap();
    Employee::new(id, "쑥".into(), "개발자".into())
}

#[test]
fn role_text_joins_the_job_and_company_notes() {
    let mut e = ssuk();
    e.dept = "개발팀".into();
    let role = role_text(&e, "요청받은 범위만 고친다.", "테스트를 먼저 쓸 것");
    for part in [
        "쑥",
        "개발자",
        "개발팀",
        "요청받은 범위만 고친다.",
        "모두에게 알릴 것",
        "테스트를 먼저 쓸 것",
    ] {
        assert!(role.contains(part), "{part}: {role}");
    }
}

#[test]
fn empty_parts_leave_no_heading_in_the_role_text() {
    let role = role_text(&ssuk(), " \n", "  \n");
    for no in ["직무에서 지킬 것", "모두에게 알릴 것", "부서"] {
        assert!(!role.contains(no), "{no}: {role}");
    }
}

/// 뒤에 다른 글이 오면 양식의 마지막 칸에 들어갈 것으로 읽힐 수 있음.
#[test]
fn report_form_is_the_last_thing_in_the_role_text() {
    let role = role_text(&ssuk(), "요청받은 범위만 고친다.", "테스트를 먼저 쓸 것");
    assert!(role.trim_end().ends_with(crate::report::FORM.trim_end()));
    assert_eq!(role.matches("## 확인한 것").count(), 1);
}

#[test]
fn employee_saved_before_the_staff_room_still_opens() {
    let mut v = serde_json::to_value(ssuk()).unwrap();
    for new in ["look", "dept", "ask_always", "next"] {
        assert!(v.as_object_mut().unwrap().remove(new).is_some(), "{new}");
    }
    let e: Employee = serde_json::from_value(v).unwrap();
    assert_eq!((e.look, e.ask_always, e.next), (None, false, None));
    assert_eq!(e.dept, "");
}
