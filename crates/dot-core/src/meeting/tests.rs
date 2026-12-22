use super::*;

fn id(s: &str) -> EmployeeId {
    EmployeeId::new(s).unwrap()
}

fn open(limit: usize) -> Meeting {
    let person = |i: &str, n: &str| Person::new(id(i), n.into(), "개발자".into());
    let people = vec![person("mint", "민트"), person("pat", "팥")];
    Meeting::new(3, "결제를 고칠까 새로 짤까?".into(), people, limit)
}

/// 차례를 받아 말함. 받은 글을 돌려줌.
fn speak(m: &mut Meeting, says: &str) -> (EmployeeId, String) {
    let (to, text) = m.give().expect("차례가 있어야 함");
    m.prompted(&to, &text);
    assert!(m.stopped(&to, Some(says)));
    (to, text)
}

#[test]
fn each_hears_what_the_others_said() {
    let mut m = open(5);
    let (to, text) = speak(&mut m, "고쳐 쓰죠.\n\n[더 논의]");
    assert_eq!(to, id("mint"));
    assert!(is_meeting(&text) && text.contains("새로 짤까?") && text.contains("- 팥 (개발자)"));
    let (to, text) = speak(&mut m, "새로 짜죠.\n[더 논의]");
    assert_eq!(to, id("pat"));
    assert!(text.contains("민트: 고쳐 쓰죠.") && !text.contains("민트: 고쳐 쓰죠.\n\n["));
    m.say("이번 주에 끝나야 해".into());
    let (to, text) = speak(&mut m, "그럼 고치죠.\n[동의]");
    assert_eq!(to, id("mint"));
    // 이미 들은 안건과 자기가 한 말은 다시 보내지 않음
    assert!(text.contains("팥: 새로 짜죠.") && text.contains("사장: 이번 주에 끝나야 해"));
    assert!(!text.contains("새로 짤까?") && !text.contains("고쳐 쓰죠."));
    assert_eq!(m.lines[0].text, "고쳐 쓰죠.");
}

#[test]
fn ends_when_everyone_agrees_after_hearing_all() {
    let mut m = open(5);
    speak(&mut m, "가\n[동의]");
    speak(&mut m, "나\n[동의]");
    assert_eq!(m.stage, Stage::Talking);
    speak(&mut m, "다\n**[동의]**");
    // 모두가 서로의 말을 한 번씩 들은 뒤의 동의만 셈
    assert_eq!(m.stage, Stage::Talking);
    speak(&mut m, "라\n[동의]");
    assert_eq!(m.stage, Stage::Writing);
    let (to, text) = speak(&mut m, "# 고쳐 쓴다\n## 검토 결과\n- 싸다");
    assert_eq!(to, id("mint"));
    assert!(text.contains("## 정해 주세요") && text.contains("팥: 라"));
    assert_eq!(m.stage, Stage::Reported);
    assert_eq!(m.report.as_ref().unwrap().title, "고쳐 쓴다");
    assert!(m.calls_me());
    assert_eq!(m.give(), None);
}

#[test]
fn my_opinion_reopens_the_question() {
    let mut m = open(5);
    speak(&mut m, "가\n[동의]");
    speak(&mut m, "나\n[동의]");
    m.say("보안도 봐 줘".into());
    speak(&mut m, "다\n[동의]");
    assert_eq!(m.stage, Stage::Talking);
    speak(&mut m, "라\n[동의]");
    assert_eq!(m.stage, Stage::Writing);
}

#[test]
fn ends_at_the_limit_without_agreement() {
    let mut m = open(2);
    for _ in 0..4 {
        assert_eq!(m.stage, Stage::Talking);
        speak(&mut m, "아니요\n[더 논의]");
    }
    assert_eq!(m.stage, Stage::Writing);
}

#[test]
fn answer_to_other_work_is_not_a_speech() {
    let mut m = open(5);
    let (to, text) = m.give().unwrap();
    // 차례가 가기 전에 하던 일이 끝남
    assert!(!m.stopped(&to, Some("파일을 고쳤어요")));
    assert!(!m.stopped(&id("pat"), Some("다른 일")));
    m.prompted(&to, "다른 말");
    assert!(!m.stopped(&to, Some("다른 답")));
    assert_eq!(m.give(), None);
    m.prompted(&to, &text);
    assert!(m.stopped(&to, Some("제 생각은요")));
    assert_eq!(m.lines.len(), 1);
}

#[test]
fn pause_lets_the_speaker_finish() {
    let mut m = open(5);
    let (to, text) = m.give().unwrap();
    m.prompted(&to, &text);
    m.pause();
    assert!(m.stopped(&to, Some("가")));
    assert_eq!(m.give(), None);
    m.resume();
    assert_eq!(m.give().unwrap().0, id("pat"));
}

#[test]
fn trouble_gives_the_same_turn_again() {
    let mut m = open(5);
    speak(&mut m, "가");
    let (to, old) = m.give().unwrap();
    m.prompted(&to, &old);
    m.trouble("팥이 퇴근했어요".into());
    assert!(m.calls_me());
    m.resume();
    let (again, new) = m.give().unwrap();
    assert_eq!(again, to);
    // 늦게 온 옛 답은 받지 않음
    assert!(!m.stopped(&to, Some("옛 답")));
    assert!(new.contains("민트: 가"));
    m.prompted(&to, &new);
    assert!(m.stopped(&to, None));
    assert_eq!(m.lines.len(), 1);
    assert!(m.calls_me());
}

#[test]
fn report_can_be_asked_early_and_discussed_again() {
    let mut m = open(5);
    m.conclude();
    assert_eq!(m.stage, Stage::Talking);
    speak(&mut m, "가");
    let (to, text) = m.give().unwrap();
    m.prompted(&to, &text);
    m.conclude();
    // 말하던 사람까지는 들음
    assert_eq!(m.give(), None);
    assert!(m.stopped(&to, Some("나")));
    speak(&mut m, "# 끝");
    assert_eq!(m.stage, Stage::Reported);
    m.again("비용도 따져 줘".into());
    assert_eq!((m.stage, m.limit), (Stage::Talking, 3));
    assert!(m.report.is_none());
    let (_, text) = m.give().unwrap();
    assert!(text.contains("사장: 비용도 따져 줘"));
    m.end();
    assert_eq!((m.stage, m.give()), (Stage::Ended, None));
}

#[test]
fn report_keeps_what_does_not_fit() {
    let r = Report::parse(
        "먼저 말하면\n# 고쳐 쓴다\n\n## 검토 결과\n- 하나\n### 자세히\n- 둘\n## **정해 주세요**\n언제?\n## 다음 할 일\n없음",
    );
    assert_eq!(r.title, "고쳐 쓴다");
    assert_eq!(r.rest, "먼저 말하면");
    assert_eq!(r.parts[0], "- 하나\n### 자세히\n- 둘");
    assert_eq!(
        [&r.parts[1], &r.parts[3], &r.parts[4]],
        ["", "언제?", "없음"]
    );
    let r = Report::parse("양식 없이 쓴 글");
    assert_eq!((r.title.as_str(), r.rest.as_str()), ("", "양식 없이 쓴 글"));
}

#[test]
fn saved_meeting_comes_back() {
    let mut m = open(5);
    speak(&mut m, "가");
    let saved = serde_json::to_string(&m).unwrap();
    let mut back: Meeting = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, m);
    assert_eq!(back.give().unwrap().0, id("pat"));
}

#[test]
fn report_title_is_never_the_blank_form() {
    let r = Report::parse("# 결론 한 줄\n\n파일로 저장한다\n자세한 말\n## 검토 결과\n- 하나");
    assert_eq!(
        (r.title.as_str(), r.rest.as_str()),
        ("파일로 저장한다", "자세한 말")
    );
    let r = Report::parse("# 결론 한 줄: 파일로 저장한다\n## 검토 결과\n- 하나");
    assert_eq!((r.title.as_str(), r.rest.as_str()), ("파일로 저장한다", ""));
}
