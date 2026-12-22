//! 올리거나 누르거나 상태가 바뀌어도 화면의 다른 것이 움직이지 않는지.

use super::tests::*;
use super::*;
use crate::chat_view::tests::{desk, edit_request};
use dot_core::hooks::AskId;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::{Harness, kittest::NodeT, kittest::Queryable};

type H = Harness<'static, S>;

/// 이름이 있는 모든 것의 자리.
fn spots(h: &H) -> Vec<(String, Rect)> {
    let all = h.root().children_recursive();
    let named = all.filter_map(|n| {
        let node = n.accesskit_node();
        let name = node.label().or_else(|| node.value())?;
        Some((format!("{:?} {name}", node.role()), n.rect()))
    });
    named.collect()
}

fn moved(before: &[(String, Rect)], h: &H) -> Vec<(String, Rect)> {
    let now = spots(h);
    let gone = before.iter().filter(|s| !now.contains(s));
    gone.cloned().collect()
}

fn press(h: &mut H, at: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
}

fn screens() -> Vec<(&'static str, H)> {
    let mut asked = desk(&[edit_request(AskId(uuid::Uuid::new_v4()))]);
    asked.presence = Presence::Waiting;
    let mut list = show(busy_company());
    list.state_mut().shell.chosen.clear();
    let mut hire = show(busy_company());
    hire.run_steps(2);
    hire.get_by_label("새 직원 채용").click();
    let info = show(building(1, desk(&[])));
    info.get_by_label("회사 정보").click();
    let mut all = vec![
        ("list", list),
        ("chat", show(building(1, asked))),
        ("hire", hire),
        ("info", info),
    ];
    all.extend(empty_views().into_iter().map(|(n, v)| (n, show(v))));
    all
}

#[test]
fn nothing_moves_when_a_button_is_hovered_or_pressed() {
    let away = pos2(2.0, 2.0);
    for (name, mut h) in screens() {
        // 좁은 창에서는 사무실을 끌어 옮길 수 있어 넓은 창에서 봄
        h.set_size([1601.0, 901.0].into());
        h.event(Event::PointerMoved(away));
        h.run_steps(5);
        let before = spots(&h);
        let buttons = before.iter().filter(|(n, _)| n.starts_with("Button "));
        for (button, rect) in buttons {
            let at = rect.center();
            h.event(Event::PointerMoved(at));
            h.run_steps(3);
            assert_eq!(moved(&before, &h), [], "{name}: {button} 위에 올림");
            press(&mut h, at, true);
            assert_eq!(moved(&before, &h), [], "{name}: {button} 누름");
            // 밖에서 떼면 눌리지 않음
            h.event(Event::PointerMoved(away));
            press(&mut h, away, false);
            assert_eq!(moved(&before, &h), [], "{name}: {button} 뗌");
        }
    }
}

#[test]
fn button_keeps_its_size_when_it_becomes_usable() {
    let mut h = show(empty_views().remove(0).1);
    let before = h.get_by_label("들이기").rect();
    h.state_mut().shell.first_company = MoveIn {
        name: "도토리".into(),
        folder: "D:/work".into(),
        ..MoveIn::default()
    };
    h.run_steps(3);
    assert_eq!(h.get_by_label("들이기").rect(), before);
}

#[test]
fn notices_do_not_push_the_screen() {
    let mut h = show(busy_company());
    let before = spots(&h);
    h.state_mut().view.here.as_mut().unwrap().1.core = CoreState::Connecting;
    h.state_mut().shell.refused = Some("이미 있는 아이디예요".into());
    h.run_steps(10);
    h.get_by_label_contains("잇는 중");
    assert_eq!(moved(&before, &h), []);
    h.get_by_label("알겠어요").click();
    h.run_steps(3);
    assert!(h.query_by_label("이미 있는 아이디예요").is_none());
}

#[test]
fn asking_before_clock_out_does_not_push_the_chat() {
    let mut busy = desk(&[edit_request(AskId(uuid::Uuid::new_v4()))]);
    busy.presence = Presence::Waiting;
    let mut h = show(building(1, busy));
    let before = h.get_by_label("파일을 고쳐도 될까요?").rect();
    let top = h.get_by_label("쑥").rect();
    let first = h.get_by_label("퇴근").rect().center();
    h.get_by_label("퇴근").click();
    h.run_steps(5);
    // 두 번 눌러도 퇴근되지 않음
    assert!(!h.get_by_label("퇴근시키기").rect().contains(first));
    assert_eq!(h.get_by_label("파일을 고쳐도 될까요?").rect(), before);
    assert_eq!(h.get_by_label("쑥").rect(), top);
}

#[test]
fn list_keeps_its_width_when_it_gets_long() {
    let mut h = show(busy_company());
    h.set_size([1280.0, 1400.0].into());
    h.run_steps(10);
    let wide = |h: &H| h.get_by_label_contains("메밀 ·").rect().width();
    let before = wide(&h);
    h.set_size([1280.0, 700.0].into());
    h.run_steps(10);
    assert_eq!(wide(&h), before);
}
