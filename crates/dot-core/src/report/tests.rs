use super::*;

const GOOD: &str = "\
# 재시도 로직을 분리했습니다

## 한 일
- 재시도 로직을 별도 모듈로 옮김
- 중복 결제를 막는 테스트 4개 추가

## 확인한 것
- 확인함: 테스트 38개 모두 통과
- 아직: 실제 결제사 연결은 시험하지 못함

## 정해 주세요
재시도는 몇 번까지 할까요?
- 3번 (추천)
- 5번
추천 까닭: 결제가 늦어도 10초 안에 끝나요

## 다음 할 일
정해 주신 횟수를 넣고 시험 환경에서 확인
";

fn read(text: &str) -> WorkReport {
    WorkReport::read(text).expect("보고서여야 함")
}
fn states(r: &WorkReport) -> Vec<(Option<bool>, &str)> {
    r.checks.iter().map(|c| (c.sure, c.text.as_str())).collect()
}
fn choices(r: &WorkReport) -> Vec<(&str, bool)> {
    let q = r.question.as_ref().unwrap();
    q.choices
        .iter()
        .map(|c| (c.text.as_str(), c.pick))
        .collect()
}

#[test]
fn one_line_before_the_form_is_the_title() {
    let body = "\n\n## 한 일\n- 하나\n## 확인한 것\n- 확인함: 둘\n## 다음 할 일\n없음";
    let r = read(&format!("add를 고쳤습니다.{body}"));
    assert_eq!(
        (r.title.as_str(), r.rest.as_str()),
        ("add를 고쳤습니다.", "")
    );
    // 어느 줄이 제목인지 모르면 짐작하지 않음
    let r = read(&format!("고쳤어요.\n한 가지 더 있어요.{body}"));
    assert_eq!(r.title, "");
    assert_eq!(r.rest, "고쳤어요.\n한 가지 더 있어요.");
    // 제목이 하나뿐인 글은 여전히 보고서가 아님
    assert_eq!(WorkReport::read("이렇게 했어요\n## 한 일\n- 하나"), None);
}

#[test]
fn full_report_is_read() {
    let r = read(GOOD);
    assert_eq!(r.title, "재시도 로직을 분리했습니다");
    assert_eq!(
        r.did,
        [
            "재시도 로직을 별도 모듈로 옮김",
            "중복 결제를 막는 테스트 4개 추가"
        ]
    );
    assert_eq!(
        states(&r),
        [
            (Some(true), "테스트 38개 모두 통과"),
            (Some(false), "실제 결제사 연결은 시험하지 못함")
        ]
    );
    assert_eq!(choices(&r), [("3번", true), ("5번", false)]);
    let q = r.question.as_ref().unwrap();
    assert_eq!(q.text, "재시도는 몇 번까지 할까요?");
    assert_eq!(q.why, "추천 까닭: 결제가 늦어도 10초 안에 끝나요");
    assert_eq!(r.next, "정해 주신 횟수를 넣고 시험 환경에서 확인");
    assert_eq!(r.rest, "");
    assert_eq!(r.missing(), [""; 0]);
}

#[test]
fn ordinary_answers_are_not_reports() {
    for text in [
        "안녕하세요! 무엇을 도와드릴까요?",
        "# 답\n\n재시도는 3번이에요",
        "# 고쳐 쓴다\n## 검토 결과\n- 싸다\n## 정해 주세요\n언제?\n## 다음 할 일\n없음",
        "## 한 일",
        "",
    ] {
        assert_eq!(WorkReport::read(text), None, "{text}");
    }
}

#[test]
fn missing_parts_are_named() {
    let r = read("## 한 일\n- 고침\n## 확인한 것\n");
    assert_eq!(r.missing(), ["제목", "확인한 것", "다음 할 일"]);
    // "없음"은 직원이 쓴 것임
    let r = read("# 고쳤어요\n## 한 일\n- 고침\n## 확인한 것\n없음\n## 다음 할 일\n없음");
    assert_eq!(r.missing(), [""; 0]);
    assert_eq!(states(&r), [(None, "없음")]);
}

#[test]
fn blank_form_is_not_filled() {
    let r = read(
        "# (결과 한 줄)\n## 한 일\n- (바뀐 것. 3줄까지)\n## 확인한 것\n- 확인함: 봄\n## 다음 할 일\n(한 줄)",
    );
    assert_eq!(r.missing(), ["제목", "한 일", "다음 할 일"]);
}

#[test]
fn unmarked_check_is_not_called_checked() {
    let r = read(
        "# 끝\n## 한 일\n- 고침\n## 확인한 것\n- 시험을 돌림\n- **확인함**: 화면\n- [아직] 배포\n확인함:\n- 파일 저장\n아직\n- 한글 이름\n",
    );
    assert_eq!(
        states(&r),
        [
            (None, "시험을 돌림"),
            (Some(true), "화면"),
            (Some(false), "배포"),
            (Some(true), "파일 저장"),
            (Some(false), "한글 이름"),
        ]
    );
}

#[test]
fn words_that_only_start_like_a_mark_are_kept() {
    let r = read("# 끝\n## 한 일\n- 고침\n## 확인한 것\n- 확인함수를 고침\n- 아직도 느림\n");
    assert_eq!(
        states(&r),
        [(None, "확인함수를 고침"), (None, "아직도 느림")]
    );
}

#[test]
fn nothing_to_decide_is_no_question() {
    for text in ["없음", "- 없음", "없습니다.", ""] {
        let r = read(&format!("# 끝\n## 한 일\n- 고침\n## 정해 주세요\n{text}\n"));
        assert_eq!(r.question, None, "{text}");
    }
}

#[test]
fn question_without_choices_is_answered_in_words() {
    let r = read("# 끝\n## 한 일\n- 고침\n## 정해 주세요\n이름을 무엇으로 할까요?");
    assert_eq!(r.question.as_ref().unwrap().text, "이름을 무엇으로 할까요?");
    assert_eq!(choices(&r), []);
}

/// 어느 물음의 답인지 모르는 버튼을 만들지 않음.
#[test]
fn two_questions_get_no_buttons() {
    let r =
        read("# 끝\n## 한 일\n- 고침\n## 정해 주세요\n몇 번?\n- 3번\n- 5번\n언제?\n- 오늘\n- 내일");
    assert_eq!(choices(&r), []);
    let text = &r.question.as_ref().unwrap().text;
    assert!(text.contains("몇 번?") && text.contains("- 내일"), "{text}");
}

#[test]
fn choices_keep_their_words() {
    let r = read(
        "# 끝\n## 한 일\n- 고침\n## 정해 주세요\n어떻게 할까요?\n1. **그대로 둠** [추천]\n2. 추천하지 않지만 지움\n3) 3.5초만 기다림\n",
    );
    assert_eq!(
        choices(&r),
        [
            ("그대로 둠", true),
            ("추천하지 않지만 지움", false),
            ("3.5초만 기다림", false)
        ]
    );
}

#[test]
fn words_outside_the_form_are_kept() {
    let r = read("다 했어요.\n\n# 고쳤어요\n**한 일**\n- 하나\n## 확인한 것\n- 확인함: 둘");
    assert_eq!(
        (r.title.as_str(), r.rest.as_str()),
        ("고쳤어요", "다 했어요.")
    );
    assert_eq!(r.did, ["하나"]);
}

#[test]
fn form_told_to_employees_is_the_form_that_is_read() {
    let form = &FORM[FORM.find("\n# ").unwrap()..];
    let form = form.replace("(결과 한 줄)", "고쳤어요");
    let filled: String = form
        .lines()
        .map(|l| l.replace(['(', ')'], "") + "\n")
        .collect();
    let r = read(&filled);
    assert_eq!(r.missing(), [""; 0]);
    assert_eq!(r.checks.len(), 2);
    assert_eq!(r.question.unwrap().choices.len(), 2);
}

#[test]
fn replies_say_what_they_answer() {
    let answer = Reply::Answer {
        question: "몇 번까지 할까요?".into(),
        answer: "3번".into(),
    };
    let text = answer.text();
    assert!(
        text.contains("몇 번까지 할까요?") && text.ends_with("3번"),
        "{text}"
    );
    let redo = Reply::Redo("시험이 빠졌어요".into()).text();
    assert!(
        redo.starts_with('[') && redo.ends_with("시험이 빠졌어요"),
        "{redo}"
    );
    // 다음 업무는 적은 그대로 감
    assert_eq!(
        Reply::Next("문서도 고쳐 줘".into()).text(),
        "문서도 고쳐 줘"
    );
    let again = Reply::Rewrite {
        missing: vec!["확인한 것".into()],
    };
    assert!(again.text().contains("확인한 것") && is_rewrite(&again.text()));
    assert!(!is_rewrite("보고서 다시 써 줘"));
}
