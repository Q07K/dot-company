//! 결재함.

use super::tests::*;
use super::*;
use crate::chat_view::tests::{desk, edit_request};
use dot_core::{
    chat::Entry,
    hooks::{Answer, AskId},
};
use eframe::egui::{Event, Key, Modifiers, Pos2, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use std::time::{Duration, Instant};
use uuid::Uuid;

type H = Harness<'static, S>;

fn staff(n: usize) -> EmployeeId {
    EmployeeId::new(&format!("staff-{n}")).unwrap()
}

/// 직원마다 결재 하나씩. 뒤에 있는 직원이 더 오래 기다림.
fn asking(names: &[&str]) -> (BuildingView, Vec<AskId>) {
    let now = Instant::now();
    let asks: Vec<_> = names.iter().map(|_| AskId(Uuid::new_v4())).collect();
    let mut view = building(1, desk(&[]));
    let desks = names.iter().zip(&asks).enumerate().map(|(n, (name, ask))| {
        let mut d = desk(&[edit_request(*ask)]);
        d.employee.id = staff(n);
        d.employee.name = (*name).into();
        d.presence = Presence::Waiting;
        d.since = now.checked_sub(Duration::from_secs(60 * n as u64));
        d
    });
    view.here.as_mut().unwrap().1.desks = desks.collect();
    (view, asks)
}

/// 결재함을 열고 눌러도 되는 때까지 기다림.
pub(super) fn inbox(view: BuildingView) -> H {
    let mut h = show(view);
    h.state_mut().shell.chosen.clear();
    h.run_steps(2);
    open(&mut h);
    h.run_steps(8);
    h
}

fn open(h: &mut H) {
    h.get_by_role_and_label(Role::Tab, "결재함").click();
    h.run_steps(2);
}

fn click(h: &mut H, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(1);
}

/// 앱이 답을 받아 직원이 다시 일하게 됨.
fn gone(h: &mut H, n: usize) {
    let desks = &mut h.state_mut().view.here.as_mut().unwrap().1.desks;
    desks[n].presence = Presence::Idle;
    h.run_steps(1);
}

fn answers(h: &H) -> Vec<(AskId, Answer)> {
    let all = h.state().done.iter().filter_map(|o| match o {
        BuildingOrder::On(f, Order::Answer { ask, answer, .. }) => {
            assert_eq!(*f, floor(1));
            Some((*ask, answer.clone()))
        }
        _ => None,
    });
    all.collect()
}

fn front(h: &H, name: &str) -> bool {
    h.query_by_label(&format!("{name}의 서류")).is_some()
}

#[test]
fn oldest_paper_is_first_and_the_next_follows() {
    let (view, asks) = asking(&["민트", "팥", "콩"]);
    let mut h = inbox(view);
    assert!(front(&h, "콩"));
    h.get_by_label("남은 서류 3");
    click(&mut h, "허용");
    assert_eq!(answers(&h), [(asks[2], Answer::Allow)]);
    gone(&mut h, 2);
    assert!(front(&h, "팥"));
    h.get_by_label("남은 서류 2");
}

#[test]
fn new_front_paper_ignores_a_quick_click() {
    let (view, asks) = asking(&["민트", "팥", "콩"]);
    let mut h = inbox(view);
    // 도구 화면에서 답해 앞 서류가 저절로 사라짐
    gone(&mut h, 2);
    for name in ["허용", "거절"] {
        click(&mut h, name);
    }
    assert_eq!(answers(&h), []);
    assert!(h.query_by_label("이대로 거절").is_none());
    h.run_steps(8);
    click(&mut h, "허용");
    assert_eq!(answers(&h), [(asks[1], Answer::Allow)]);
}

#[test]
fn coming_back_to_the_inbox_waits_again() {
    let (view, _) = asking(&["민트"]);
    let mut h = inbox(view);
    h.get_by_role_and_label(Role::Tab, "사무실").click();
    h.run_steps(8);
    open(&mut h);
    click(&mut h, "허용");
    assert_eq!(answers(&h), []);
}

#[test]
fn press_on_a_paper_that_vanished_does_not_answer_the_next() {
    let (view, _) = asking(&["민트", "팥"]);
    let mut h = inbox(view);
    let at = h
        .get_by_role_and_label(Role::Button, "허용")
        .rect()
        .center();
    let press = |h: &mut H, pos: Pos2, pressed| {
        h.event(Event::PointerMoved(pos));
        h.event(Event::PointerButton {
            pos,
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(1);
    };
    press(&mut h, at, true);
    gone(&mut h, 1);
    h.run_steps(5);
    press(&mut h, at, false);
    assert_eq!(answers(&h), []);
}

#[test]
fn later_goes_to_the_back_and_comes_around() {
    let (view, _) = asking(&["민트", "팥", "콩"]);
    let mut h = inbox(view);
    for name in ["콩", "팥", "민트", "콩", "팥"] {
        assert!(front(&h, name), "{name}");
        click(&mut h, "나중에");
        h.run_steps(8);
    }
    assert_eq!(h.state().done, []);
}

#[test]
fn front_paper_stays_when_others_come_and_go() {
    let (view, _) = asking(&["민트", "팥", "콩"]);
    let mut h = inbox(view);
    click(&mut h, "나중에");
    h.run_steps(1);
    assert!(front(&h, "팥"));
    gone(&mut h, 0);
    let desks = &mut h.state_mut().view.here.as_mut().unwrap().1.desks;
    desks[0].presence = Presence::Trouble;
    desks[0].since = Instant::now().checked_sub(Duration::from_secs(9000));
    h.run_steps(2);
    assert!(front(&h, "팥"));
    h.get_by_label("남은 서류 3");
}

#[test]
fn denying_asks_for_a_word_and_keeps_it_with_its_paper() {
    let (view, asks) = asking(&["민트", "팥"]);
    let mut h = inbox(view);
    click(&mut h, "거절");
    assert_eq!(answers(&h), []);
    h.run_steps(8);
    h.event(Event::Text("시험부터 돌려 줘".into()));
    h.run_steps(2);
    // 엔터로는 답하지 않음
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(answers(&h), []);
    click(&mut h, "나중에");
    h.run_steps(8);
    assert!(front(&h, "민트"));
    assert!(h.query_by_label("이대로 거절").is_none());
    click(&mut h, "거절");
    h.run_steps(8);
    click(&mut h, "이대로 거절");
    assert_eq!(answers(&h), [(asks[0], Answer::Deny { message: None })]);
    gone(&mut h, 0);
    h.run_steps(8);
    click(&mut h, "이대로 거절");
    let message = Some("시험부터 돌려 줘".into());
    assert_eq!(answers(&h)[1], (asks[1], Answer::Deny { message }));
}

#[test]
fn double_click_on_deny_only_opens_the_word() {
    let (view, _) = asking(&["민트"]);
    let mut h = inbox(view);
    click(&mut h, "거절");
    h.run_steps(1);
    click(&mut h, "이대로 거절");
    assert_eq!(answers(&h), []);
}

#[test]
fn keyboard_cannot_answer() {
    let (view, _) = asking(&["민트"]);
    let mut h = inbox(view);
    for _ in 0..30 {
        h.key_press(Key::Tab);
        h.run_steps(1);
        for key in [Key::Space, Key::Enter] {
            h.key_press(key);
            h.run_steps(1);
        }
        if h.state().shell.place != Place::Inbox {
            open(&mut h);
            h.run_steps(8);
        }
    }
    assert_eq!(answers(&h), []);
}

#[test]
fn paper_picked_from_the_list_is_first() {
    let (view, _) = asking(&["민트", "팥", "콩"]);
    let mut h = show(view);
    h.state_mut().shell.chosen.clear();
    h.run_steps(2);
    // 목록도 오래된 것부터라 민트가 마지막임
    h.get_all_by_label("서류 보기").last().unwrap().click();
    h.run_steps(3);
    assert!(front(&h, "민트"));
}

#[test]
fn report_is_taken_or_read_in_the_chat() {
    let mut view = busy_company();
    view.here.as_mut().unwrap().1.desks[1].presence = Presence::Idle;
    let mut h = inbox(view);
    h.get_by_label("결제 재시도 분리를 끝냈어요");
    assert!(h.query_by_label("허용").is_none());
    click(&mut h, "승인");
    let order = Order::TakeReport {
        from: staff(0),
        turn: 1,
        reply: None,
    };
    assert_eq!(h.state().done, [BuildingOrder::On(floor(1), order)]);
    click(&mut h, "채팅 열기");
    h.run_steps(2);
    assert_eq!(h.state().shell.place, Place::Office);
    assert_eq!(h.state().shell.chosen[&floor(1)], staff(0));
}

#[test]
fn all_places_count_the_same() {
    let mut h = show(done_meeting());
    h.state_mut().shell.chosen.clear();
    h.run_steps(2);
    // 민트의 보고, 팥의 결재, 회의 보고서
    h.get_by_label("나를 기다리는 일 3");
    h.get_by_label_contains("· 나를 기다리는 일 3");
    h.get_by_label("기다리는 서류 3");
    open(&mut h);
    h.get_by_label("남은 서류 3");
}

#[test]
fn meeting_report_leads_to_the_meeting_room() {
    let mut view = done_meeting();
    let desks = &mut view.here.as_mut().unwrap().1.desks;
    desks.iter_mut().for_each(|d| d.presence = Presence::Idle);
    let mut h = inbox(view);
    click(&mut h, "보고서 보기");
    h.run_steps(2);
    assert_eq!(h.state().shell.place, Place::Office);
    assert!(h.state().shell.rooms[&floor(1)].open);
}

#[test]
fn no_papers_and_no_company() {
    let mut h = inbox(building(1, desk(&[])));
    h.get_by_label("기다리는 서류가 없어요");
    let closed = empty_views().into_iter().filter(|(_, v)| v.here.is_none());
    for (name, view) in closed {
        let mut h = show(view);
        assert!(
            h.query_by_role_and_label(Role::Tab, "결재함").is_none(),
            "{name}"
        );
        h.run_steps(1);
    }
    h.run_steps(1);
}

#[test]
fn nothing_moves_when_the_word_opens() {
    let (view, _) = asking(&["민트", "팥"]);
    let mut h = inbox(view);
    let at = |h: &H, name: &str| h.get_by_label(name).rect();
    let before: Vec<_> = ["허용", "나중에", "남은 서류 2", "채팅 열기", "거절"]
        .iter()
        .map(|n| at(&h, n))
        .collect();
    click(&mut h, "거절");
    h.run_steps(3);
    let after: Vec<_> = ["허용", "나중에", "남은 서류 2", "채팅 열기", "이대로 거절"]
        .iter()
        .map(|n| at(&h, n))
        .collect();
    assert_eq!(before, after);
}

/// `shots`가 부름. 그림을 그리는 시험 둘이 함께 돌면 그래픽 드라이버가 죽음.
pub(super) fn draw(dir: &std::path::Path) {
    let long: String = (0..60)
        .map(|n| format!("    let line_{n} = {n};\n"))
        .collect();
    let (mut ask, _) = asking(&["민트", "팥", "콩"]);
    let prompt = |t: &str| Entry::Hook(dot_core::claude::Hook::Prompt { text: t.into() });
    let desks = &mut ask.here.as_mut().unwrap().1.desks;
    let mut d = desk(&[
        prompt("결제 재시도 때 중복 결제가 안 되게 막아 줘"),
        Entry::Asked {
            id: AskId(Uuid::new_v4()),
            ask: dot_core::claude::Ask {
                tool: "Edit".into(),
                change: dot_core::claude::Change::Edit {
                    file: r"D:\work\dotori\src\payment\retry.ts".into(),
                    old: format!("async function retry() {{\n{long}  return charge(order)\n}}"),
                    new: format!(
                        "async function retry() {{\n  if (paid) return\n{long}  return charge(order)\n}}"
                    ),
                    everywhere: false,
                },
            },
        },
    ]);
    d.presence = Presence::Waiting;
    d.since = Instant::now().checked_sub(Duration::from_secs(21 * 60));
    d.employee.id = staff(9);
    desks.push(d);
    let mut done = busy_company();
    done.here.as_mut().unwrap().1.desks[1].presence = Presence::Idle;
    let mut trouble = busy_company();
    let desks = &mut trouble.here.as_mut().unwrap().1.desks;
    desks.truncate(1);
    desks[0].presence = Presence::Trouble;
    desks[0].failed = Some("도구를 켜지 못했어요: 프로그램을 찾을 수 없어요".into());
    let all = [
        ("ask", ask.clone(), false),
        ("deny", ask, true),
        ("done", done, false),
        ("trouble", trouble, false),
        ("empty", building(1, desk(&[])), false),
    ];
    for (name, view, deny) in all {
        for (w, tall) in [(800.0, 600.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let mut h = inbox(view.clone());
            h.set_size([w, tall].into());
            h.run_steps(8);
            if deny {
                click(&mut h, "거절");
                h.run_steps(3);
            }
            let file = format!("inbox-{name}-{w}.png");
            h.render().unwrap().save(dir.join(file)).unwrap();
        }
    }
}

/// 마우스를 움직이지 않고 "거절"과 "이대로 거절"을 이어서 누름.
#[test]
fn denying_twice_without_moving_the_mouse_answers() {
    let (view, asks) = asking(&["민트"]);
    let mut h = inbox(view);
    let pos = h
        .get_by_role_and_label(Role::Button, "거절")
        .rect()
        .center();
    h.event(Event::PointerMoved(pos));
    h.run_steps(1);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button: eframe::egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.run_steps(1);
        }
        h.run_steps(8);
    }
    assert_eq!(answers(&h), [(asks[0], Answer::Deny { message: None })]);
}
