//! 업무 보고서: 결재함의 보고 서류, 채팅의 카드, 사무실.

use super::inbox_tests::inbox;
use super::tests::*;
use super::*;
use crate::chat_view::tests::desk;
use dot_core::{
    chat::{AWAY, Entry},
    claude::Hook,
    report::Reply,
};
use eframe::egui::{Event, Key, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use std::time::{Duration, Instant};

type H = Harness<'static, S>;

const GOOD: &str = "\
# 재시도 로직을 분리했습니다

## 한 일
- 재시도 로직을 별도 모듈로 옮김
- 중복 결제를 막는 테스트 4개 추가

## 확인한 것
- 확인함: 테스트 38개 모두 통과
- 아직: 실제 결제사 연결은 시험하지 못함

## 다음 할 일
결제사 시험 환경에서 확인
";
const ASKS: &str = "
## 정해 주세요
재시도는 몇 번까지 할까요?
- 3번 (추천)
- 5번
추천 까닭: 3번이면 결제가 늦어도 10초 안에 끝나요
";
const LACKING: &str = "## 한 일\n- 재시도 로직을 옮김\n## 확인한 것\n";

fn asks() -> String {
    format!("{GOOD}{ASKS}")
}

fn prompt(text: &str) -> Entry {
    Entry::Hook(Hook::Prompt { text: text.into() })
}

fn stopped(text: &str) -> Entry {
    let last = Some(text.into());
    Entry::Hook(Hook::Stopped { last })
}

fn step(n: usize, tool: &str, target: &str, failed: bool) -> [Entry; 2] {
    let id = format!("t{n}");
    let (tool, target) = (tool.into(), target.into());
    let started = Hook::ToolStarted {
        id: id.clone(),
        tool,
        target,
    };
    let worked = Some(!failed);
    [started, Hook::ToolFinished { id, worked }].map(Entry::Hook)
}

/// 일을 마치고 이 말을 한 민트. 파일 둘을 고치고 명령 셋을 실행함.
fn reporting(last: &str) -> Desk {
    let mut all = vec![prompt("결제 재시도 때 중복 결제가 안 되게 막아 줘")];
    all.extend(step(1, "Edit", "retry.ts", false));
    all.extend(step(2, "Bash", "npm test", true));
    all.extend(step(3, "Write", "retry.test.ts", false));
    all.extend(step(4, "Bash", "npm test", false));
    all.push(stopped(last));
    let mut d = desk(&all);
    d.employee.name = "민트".into();
    d.presence = Presence::Done;
    d.since = Instant::now().checked_sub(Duration::from_secs(180));
    d
}

fn with(last: &str) -> BuildingView {
    building(1, reporting(last))
}

fn click(h: &mut H, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(1);
}

fn write(h: &mut H, text: &str) {
    h.get_by_role(Role::MultilineTextInput).focus();
    h.run_steps(2);
    h.event(Event::Text(text.into()));
    h.run_steps(2);
}

/// 보고를 받으며 간 말.
fn taken(h: &H) -> Vec<Option<Reply>> {
    let all = h.state().done.iter().map(|o| match o {
        BuildingOrder::On(f, Order::TakeReport { from, turn, reply }) => {
            assert_eq!((f, from.as_str(), *turn), (&floor(1), "ssuk", 1));
            reply.clone()
        }
        other => panic!("{other:?}"),
    });
    all.collect()
}

fn answer(text: &str) -> Option<Reply> {
    Some(Reply::Answer {
        question: "재시도는 몇 번까지 할까요?".into(),
        answer: text.into(),
    })
}

#[test]
fn report_is_laid_out_in_its_parts() {
    let h = inbox(with(&asks()));
    for text in [
        "재시도 로직을 분리했습니다",
        "재시도 로직을 별도 모듈로 옮김",
        "확인함",
        "테스트 38개 모두 통과",
        "아직",
        "실제 결제사 연결은 시험하지 못함",
        "재시도는 몇 번까지 할까요?",
        "결제사 시험 환경에서 확인",
    ] {
        h.get_by_label(text);
    }
    assert!(h.query_by_label("보고서 없음").is_none());
    // 되지 않는 것은 그리지 않음
    for no in ["회의에 올리기", "터미널 열기", "허용"] {
        assert!(h.query_by_label(no).is_none(), "{no}");
    }
}

/// 직원은 모두 통과했다고 해도, 앱이 본 실패는 그대로 보임.
#[test]
fn what_the_app_saw_is_apart_from_the_words_of_the_employee() {
    let h = inbox(with(GOOD));
    h.get_by_label("앱이 본 기록");
    h.get_by_label("고친 파일 2개");
    h.get_by_label("retry.ts, retry.test.ts");
    h.get_by_label("실행한 명령 2개");
    h.get_by_label("실패함");
    h.get_by_label("끝남");
    let mut d = reporting(GOOD);
    d.chat = desk(&[
        prompt("고쳐 줘"),
        Entry::Notice { text: AWAY.into() },
        stopped(GOOD),
    ])
    .chat;
    let h = inbox(building(1, d));
    h.get_by_label("이 일을 하는 동안 앱이 본 것이 없어요");
    h.get_by_label_contains("앱이 꺼진 적이 있어");
}

#[test]
fn approving_sends_nothing_unless_something_is_written() {
    let mut h = inbox(with(GOOD));
    click(&mut h, "승인");
    assert_eq!(taken(&h), [None]);

    let mut h = inbox(with(GOOD));
    write(&mut h, "문서도 고쳐 줘");
    // 엔터로는 가지 않음
    h.key_press(Key::Enter);
    h.run_steps(8);
    assert_eq!(taken(&h), []);
    click(&mut h, "승인하고 보내기");
    assert_eq!(taken(&h), [Some(Reply::Next("문서도 고쳐 줘".into()))]);
}

#[test]
fn redo_needs_a_word() {
    let mut h = inbox(with(GOOD));
    click(&mut h, "다시 해 오기");
    h.run_steps(2);
    assert_eq!(taken(&h), []);
    // 적을 곳으로 데려감
    h.event(Event::Text("시험이 빠졌어요".into()));
    h.run_steps(8);
    click(&mut h, "다시 해 오기");
    assert_eq!(taken(&h), [Some(Reply::Redo("시험이 빠졌어요".into()))]);
}

#[test]
fn choice_is_told_with_the_question() {
    let mut h = inbox(with(&asks()));
    assert!(h.query_by_role_and_label(Role::Button, "승인").is_none());
    click(&mut h, "5번");
    assert_eq!(taken(&h), [answer("5번")]);

    let mut h = inbox(with(&asks()));
    write(&mut h, "로그도 남겨 줘");
    click(&mut h, "3번 (추천)");
    assert_eq!(taken(&h), [answer("3번\n로그도 남겨 줘")]);
}

#[test]
fn own_words_can_be_the_answer() {
    let mut h = inbox(with(&asks()));
    click(&mut h, "직접 답하기");
    h.run_steps(2);
    assert_eq!(taken(&h), []);
    h.event(Event::Text("네 번".into()));
    h.run_steps(2);
    click(&mut h, "답 보내기");
    assert_eq!(taken(&h), [answer("네 번")]);

    let mut h = inbox(with(&asks()));
    click(&mut h, "답 없이 승인");
    assert_eq!(taken(&h), [None]);
}

#[test]
fn work_without_a_report_says_so() {
    let mut h = inbox(with("다 고쳤어요.\n시험도 돌렸어요."));
    h.get_by_label("보고서 없음");
    h.get_by_label_contains("시험도 돌렸어요.");
    click(&mut h, "보고서 써 오기");
    let again = Some(Reply::Rewrite { missing: vec![] });
    assert_eq!(taken(&h), [again]);
    let mut h = inbox(with("다 고쳤어요."));
    click(&mut h, "보고 받기");
    assert_eq!(taken(&h), [None]);
}

#[test]
fn empty_parts_are_shown_and_can_be_written_again() {
    let mut h = inbox(with(LACKING));
    h.get_by_label("빈칸 3");
    h.get_by_label("제목이 비어 있어요");
    assert_eq!(h.get_all_by_label("직원이 채우지 않았어요").count(), 2);
    click(&mut h, "다시 써 오기");
    let missing = ["제목", "확인한 것", "다음 할 일"].map(String::from).into();
    assert_eq!(taken(&h), [Some(Reply::Rewrite { missing })]);
}

#[test]
fn new_report_ignores_a_quick_click() {
    for name in ["5번", "답 없이 승인", "다시 써 오기"] {
        let last = match name {
            "다시 써 오기" => LACKING.into(),
            _ => asks(),
        };
        let mut h = inbox(with(&last));
        // 같은 직원이 다른 보고를 가져옴
        let d = &mut h.state_mut().view.here.as_mut().unwrap().1.desks[0];
        let mut more = (*d.chat).clone();
        more.apply(&prompt("문서도"));
        more.apply(&stopped(&last));
        d.chat = std::sync::Arc::new(more);
        h.run_steps(1);
        click(&mut h, name);
        assert_eq!(h.state().done, [], "{name}");
    }
}

#[test]
fn one_click_is_one_answer() {
    for name in ["3번 (추천)", "답 없이 승인"] {
        let mut h = inbox(with(&asks()));
        click(&mut h, "5번");
        // 앱이 아직 답을 받지 못함
        click(&mut h, name);
        assert_eq!(taken(&h), [answer("5번")], "{name}");
    }
}

#[test]
fn keyboard_cannot_answer_a_report() {
    for text in [asks(), LACKING.into(), "다 고쳤어요".into()] {
        let mut h = inbox(with(&text));
        for _ in 0..30 {
            h.key_press(Key::Tab);
            h.run_steps(1);
            for key in [Key::Space, Key::Enter] {
                h.key_press(key);
                h.run_steps(1);
            }
            if h.state().shell.place != Place::Inbox {
                h.get_by_role_and_label(Role::Tab, "결재함").click();
                h.run_steps(8);
            }
        }
        let took = |o: &BuildingOrder| matches!(o, BuildingOrder::On(_, Order::TakeReport { .. }));
        assert!(!h.state().done.iter().any(took), "{text}");
    }
}

#[test]
fn written_words_stay_with_their_paper() {
    let mut view = with(GOOD);
    let mut other = reporting(&asks());
    other.employee.id = EmployeeId::new("pat").unwrap();
    other.employee.name = "팥".into();
    other.since = Some(Instant::now());
    view.here.as_mut().unwrap().1.desks.push(other);
    let mut h = inbox(view);
    write(&mut h, "민트에게 할 말");
    click(&mut h, "나중에");
    h.run_steps(8);
    h.get_by_label("답 없이 승인");
    click(&mut h, "나중에");
    h.run_steps(8);
    h.get_by_label("승인하고 보내기");
}

#[test]
fn nothing_moves_when_i_write() {
    let mut h = inbox(with(&asks()));
    let names = ["나중에", "다시 해 오기", "채팅 열기", "5번", "아직"];
    let at = |h: &H| names.map(|n| h.get_by_label(n).rect());
    let green = |h: &H, n: &str| h.get_by_label(n).rect();
    let before = (at(&h), green(&h, "답 없이 승인"));
    click(&mut h, "직접 답하기");
    write(
        &mut h,
        "네 번이 좋겠어요. 그리고 그 다음에는 문서도 고쳐 주세요. 길게 적으면 줄이 넘어가요. 그래도 칸은 그대로예요.\n둘째 줄\n셋째 줄\n넷째 줄",
    );
    assert_eq!(before, (at(&h), green(&h, "답 보내기")));
}

#[test]
fn chat_shows_a_card_that_leads_to_the_inbox() {
    let mut h = show(with(&asks()));
    h.get_by_label("재시도 로직을 분리했습니다");
    assert!(h.query_by_label_contains("## 한 일").is_none());

    click(&mut h, "결재함에서 답하기");
    h.run_steps(2);
    assert_eq!(h.state().shell.place, Place::Inbox);
    h.get_by_label("민트의 서류");
}

#[test]
fn taken_card_has_no_button() {
    let mut d = reporting(&asks());
    let mut chat = (*d.chat).clone();
    chat.apply(&Entry::Taken);
    (d.chat, d.presence) = (std::sync::Arc::new(chat), Presence::Idle);
    let h = show(building(1, d));
    h.get_by_label("받은 보고예요");
    assert!(h.query_by_label("결재함에서 답하기").is_none());
}

#[test]
fn only_a_report_is_brought_to_my_seat() {
    use crate::art::Place as At;
    let place = |text: &str| office_view::places(&[reporting(text)], None)[0].place;
    assert_eq!(place(GOOD), At::Report);
    assert_eq!(place("다 고쳤어요"), At::Desk(0));
}

#[test]
fn employee_with_a_report_opens_it() {
    let mut h = show(with(GOOD));
    h.get_by_label("사무실로").click();
    h.run_steps(3);
    // 목록에도 제목이 보임
    h.get_by_label("업무 보고");
    h.get_by_label("재시도 로직을 분리했습니다");
    h.get_by_label("민트 자리").click();
    h.run_steps(3);
    assert_eq!(h.state().shell.place, Place::Inbox);
}

/// `still_tests`와 `shots`가 함께 보는 화면들.
pub(super) fn report_screens() -> Vec<(&'static str, H)> {
    let mut writing = inbox(with(&asks()));
    click(&mut writing, "직접 답하기");
    write(&mut writing, "네 번으로 해 주세요");
    let mut redo = inbox(with(GOOD));
    click(&mut redo, "다시 해 오기");
    redo.run_steps(3);
    let long = format!("먼저 알려 드려요.\n{}", asks().replace("5번", "5번까지 하고, 그래도 안 되면 사람에게 알린 다음 그 결제는 멈춰 두고 다음 날 아침에 한 번 더 시도하기"))
        .replace("분리했습니다", "분리했고 중복 결제를 막는 테스트를 더했으며 결제사 시험 환경은 아직입니다");
    // 아래쪽도 보이게 함
    let mut down = inbox(with(&long));
    down.set_size([800.0, 600.0].into());
    down.run_steps(3);
    let at = down.get_by_label("한 일").rect().center();
    down.hover_at(at);
    down.event(Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: eframe::egui::vec2(0.0, -200.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    });
    down.run_steps(8);
    vec![
        ("report", inbox(with(GOOD))),
        ("report-down", down),
        ("report-asks", inbox(with(&asks()))),
        ("report-writing", writing),
        ("report-redo", redo),
        ("report-long", inbox(with(&long))),
        ("report-lacking", inbox(with(LACKING))),
        ("report-none", inbox(with("다 고쳤어요.\n시험도 돌렸어요."))),
        ("report-chat", show(with(&asks()))),
    ]
}

/// `shots`가 부름.
pub(super) fn draw(dir: &std::path::Path) {
    for (name, mut h) in report_screens() {
        for size in [[1280.0, 800.0], [800.0, 600.0]] {
            h.set_size(size.into());
            h.run_steps(8);
            let file = format!("{name}-{}.png", size[0]);
            h.render().unwrap().save(dir.join(file)).unwrap();
        }
    }
}
