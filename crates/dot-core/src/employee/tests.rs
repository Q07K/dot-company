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
