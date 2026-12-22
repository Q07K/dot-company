//! 올리거나 누르거나 상태가 바뀌어도 화면의 다른 것이 움직이지 않는지.

use super::tests::*;
use super::*;
use crate::chat_view::tests::{desk, edit_request};
use dot_core::hooks::AskId;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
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
    let mut hire = show(with_tools(busy_company()));
    hire.run_steps(2);
    hire.get_by_label("새 직원 채용").click();
    let info = show(building(1, desk(&[])));
    info.get_by_label("회사 정보").click();
    let news = show(busy_company());
    news.get_by_label("전체 공지").click();
    let mut all = vec![
        ("news", news),
        ("list", list),
        ("chat", show(building(1, asked.clone()))),
        ("commands", commands("/")),
        ("commands-few", commands("/no")),
        ("hire", hire),
        ("info", info),
    ];
    let mut denying = super::inbox_tests::inbox(building(1, asked));
    denying.get_by_label("거절").click();
    denying.run_steps(3);
    all.push(("inbox-deny", denying));
    all.push(("inbox", super::inbox_tests::inbox(done_meeting())));
    all.extend(super::report_tests::report_screens());
    all.extend(rooms());
    all.extend(tool_rooms());
    all.extend(super::account_tests::account_screens());
    all.extend(super::staff_tests::staff_rooms());
    all.extend(super::theme_tests::theme_rooms());
    all.extend(empty_views().into_iter().map(|(n, v)| (n, show(v))));
    all
}

/// 1층이 이 테마를 입음.
fn dress(h: &mut H, theme: &str) {
    if let Some(f) = h.state_mut().view.floors.first_mut() {
        f.theme = theme.into();
    }
    h.run_steps(3);
}

#[test]
fn every_theme_keeps_everything_in_place() {
    let named = |h: &H| {
        let mut all = spots(h);
        // 테마 이름과 설명은 바뀌는 것이 맞음
        all.retain(|(n, _)| !n.starts_with("Label ") && !n.starts_with("TextRun "));
        all
    };
    for (name, mut h) in screens() {
        let settings = h.state().shell.place == Place::Settings;
        dress(&mut h, "");
        let before = if settings { named(&h) } else { spots(&h) };
        for t in themes() {
            dress(&mut h, &t.id);
            let now = if settings { named(&h) } else { spots(&h) };
            assert_eq!(before, now, "{name}: {}", t.name);
        }
        // 내 테마에는 할 수 있는 것이 더 있어 버튼이 다름. 나머지는 그대로여야 함
        let mine = super::theme_tests::mine();
        let id = mine.id.clone();
        let all = &mut h.state_mut().view.themes;
        all.retain(|t| t.id != id);
        all.push(std::sync::Arc::new(mine));
        dress(&mut h, &id);
        let now = if settings { named(&h) } else { spots(&h) };
        let both = before
            .iter()
            .filter(|(n, _)| now.iter().any(|(m, _)| m == n));
        let both: Vec<_> = both.collect();
        assert!(both.len() + 1 >= before.len(), "{name}");
        for spot in both {
            assert!(now.contains(spot), "{name}: {spot:?}");
        }
    }
}

#[test]
fn nothing_moves_when_a_button_is_hovered_or_pressed() {
    press_all(screens());
}

/// 글자가 밝은 테마로도 한 번 더 봄.
#[test]
fn nothing_moves_in_another_theme() {
    let mut all = screens();
    all.iter_mut().for_each(|(_, h)| dress(h, "space"));
    press_all(all);
}

fn press_all(screens: Vec<(&'static str, H)>) {
    let away = pos2(2.0, 2.0);
    for (name, mut h) in screens {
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
            // 사무실 안에서 밖으로 끌면 사무실이 따라오는 것이 맞음. 아래 시험에서 봄
            if in_office(button) {
                continue;
            }
            press(&mut h, at, true);
            assert_eq!(moved(&before, &h), [], "{name}: {button} 누름");
            // 밖에서 떼면 눌리지 않음
            h.event(Event::PointerMoved(away));
            press(&mut h, away, false);
            assert_eq!(moved(&before, &h), [], "{name}: {button} 뗌");
        }
    }
}

fn in_office(button: &str) -> bool {
    [" 자리", " 빈 책상", " 회의실 들어가기"]
        .iter()
        .any(|n| button.ends_with(n))
}

#[test]
fn office_stays_when_the_hand_trembles_on_a_person() {
    let open = || {
        let mut h = show(busy_company());
        h.set_size([1601.0, 901.0].into());
        h.run_steps(5);
        h
    };
    let all: Vec<_> = spots(&open());
    let seats: Vec<_> = all.iter().filter(|(n, _)| in_office(n)).collect();
    assert!(seats.len() > 3);
    for (seat, rect) in seats {
        let (mut h, at) = (open(), rect.center());
        h.event(Event::PointerMoved(at));
        press(&mut h, at, true);
        assert_eq!(moved(&all, &h), [], "{seat} 누름");
        h.event(Event::PointerMoved(at + vec2(2.0, 1.0)));
        h.run_steps(3);
        assert_eq!(moved(&all, &h), [], "{seat} 누른 채 떨림");
    }
}

/// 왼쪽으로 끎.
fn drag(h: &mut H, from: Pos2, by: f32) {
    h.event(Event::PointerMoved(from));
    h.run_steps(1);
    press(h, from, true);
    for n in 1..=10 {
        let at = from - vec2(by * n as f32 / 10.0, 0.0);
        h.event(Event::PointerMoved(at));
        h.run_steps(1);
    }
    // 놓은 뒤 미끄러지지 않게 잠깐 멈춤
    h.run_steps(5);
    press(h, from - vec2(by, 0.0), false);
    h.run_steps(5);
}

#[test]
fn office_can_be_dragged_while_chatting() {
    let mut h = show(building(1, desk(&[])));
    h.set_size([1600.0, 1000.0].into());
    h.run_steps(5);
    let seat = |h: &H| h.get_by_label("빈 책상").rect().left();
    h.get_by_label("사무실로").click();
    h.run_steps(5);
    let before = seat(&h);
    // 채팅을 열어도 사무실은 그대로 있음
    h.get_by_label("쑥 · 대기").click();
    h.run_steps(5);
    assert_eq!(seat(&h), before);
    drag(&mut h, pos2(500.0, 470.0), 200.0);
    assert!(seat(&h) < before - 150.0);
    let moved = seat(&h);
    // 옮긴 자리는 채팅을 닫아도 그대로
    h.get_by_label("사무실로").click();
    h.run_steps(5);
    assert_eq!(seat(&h), moved);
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

#[test]
fn hire_form_stays_when_a_tool_is_chosen() {
    let mut h = show(with_tools(busy_company()));
    h.get_by_label("새 직원 채용").click();
    h.run_steps(3);
    let before: Vec<_> = spots(&h)
        .into_iter()
        .filter(|(n, _)| n.starts_with("Button "))
        .collect();
    // 고르는 칸은 이름에 고른 것이 들어 있어 자리만 견줌
    let fixed: Vec<_> = before
        .iter()
        .filter(|(n, _)| !n.contains("모델: ") && !n.contains("사고 수준: "))
        .cloned()
        .collect();
    let picks = |h: &H| ["모델", "사고 수준"].map(|n| super::account_tests::field(h, n).rect());
    let (at, look) = (picks(&h), |h: &H, name: &str| {
        assert_eq!(moved(&fixed, h), [], "{name}");
    });
    for name in ["Codex", "내 도구", "Claude Code"] {
        h.get_by_label(name).click();
        h.run_steps(3);
        look(&h, name);
        assert_eq!(picks(&h), at, "{name}");
    }
    for (what, word) in [
        ("모델", "Haiku 4.5"),
        ("모델", "내 모델 · 집 서버"),
        ("모델", "Opus 5.5"),
        ("사고 수준", "높음 · high"),
    ] {
        super::account_tests::open(&mut h, what);
        look(&h, "펼침");
        assert_eq!(picks(&h), at, "{what} 펼침");
        h.get_by_label(word).click();
        h.run_steps(3);
        look(&h, word);
        assert_eq!(picks(&h), at, "{word}");
    }
}
