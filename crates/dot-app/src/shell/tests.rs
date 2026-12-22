use super::*;
use crate::chat_view::tests::desk;
use dot_core::{
    building::{Floor, FloorView},
    company::CoreState,
};
use eframe::egui::{Event, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};

pub(crate) fn floor(n: u32) -> FloorId {
    format!("0000000{n}").try_into().unwrap()
}

pub(crate) fn building(at: u32, desk: Desk) -> BuildingView {
    let view = |number: u32, name: &str, waiting| FloorView {
        floor: Floor {
            id: floor(number),
            number,
            closed: false,
        },
        name: name.into(),
        waiting,
        working: 0,
        staff: 1,
        broken: None,
        opening: false,
    };
    BuildingView {
        floors: vec![view(1, "도토리상점", 0), view(2, "밤나무", 3)],
        at: Some(floor(at)),
        here: Some((
            floor(at),
            View {
                name: if at == 1 {
                    "도토리상점"
                } else {
                    "밤나무"
                }
                .into(),
                folder: r"D:\work\dotori".into(),
                notes: String::new(),
                desks: vec![desk],
                waiting: 0,
                core: CoreState::Ready,
                save_error: None,
            },
        )),
    }
}

struct S {
    shell: Shell,
    view: BuildingView,
    done: Vec<BuildingOrder>,
}

fn show(view: BuildingView) -> Harness<'static, S> {
    let state = S {
        shell: Shell::default(),
        view,
        done: vec![],
    };
    let mut h = Harness::builder()
        .with_size([1000.0, 700.0])
        .with_step_dt(0.1)
        .with_context_setup(crate::theme::set)
        .build_ui_state(
            |ui, s: &mut S| s.done.extend(s.shell.ui(ui, &s.view)),
            state,
        );
    h.run_steps(2);
    h
}

fn draft(h: &Harness<'static, S>) -> String {
    let value = h.get_by_role(Role::MultilineTextInput).value();
    value.unwrap_or_default()
}

#[test]
fn draft_stays_with_its_floor() {
    let mut h = show(building(1, desk(&[])));
    h.get_by_role(Role::MultilineTextInput).focus();
    h.run_steps(2);
    h.event(Event::Text("1층 비밀".into()));
    h.run_steps(2);
    assert_eq!(draft(&h), "1층 비밀");
    h.state_mut().view = building(2, desk(&[]));
    h.run_steps(2);
    assert_eq!(draft(&h), "");
    h.state_mut().view = building(1, desk(&[]));
    h.run_steps(2);
    assert_eq!(draft(&h), "1층 비밀");
}

#[test]
fn undo_does_not_bring_text_from_other_floor() {
    let mut h = show(building(1, desk(&[])));
    let write = |h: &mut Harness<'static, S>, text: &str| {
        h.get_by_role(Role::MultilineTextInput).focus();
        h.run_steps(2);
        h.event(Event::Text(text.into()));
        h.run_steps(20);
    };
    write(&mut h, "1층 비밀");
    h.state_mut().view = building(2, desk(&[]));
    h.run_steps(2);
    write(&mut h, "2층");
    for _ in 0..4 {
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::Z);
        h.run_steps(2);
        assert!(!draft(&h).contains("비밀"));
    }
}

#[test]
fn floor_button_goes_there() {
    let mut h = show(building(1, desk(&[])));
    h.get_by_label_contains("밤나무").click();
    h.run_steps(2);
    assert_eq!(h.state().done, [BuildingOrder::GoTo(floor(2))]);
}

#[test]
fn hire_needs_a_free_id() {
    let mut h = show(building(1, desk(&[])));
    h.get_by_label("채용").click();
    h.run_steps(2);
    h.state_mut().shell.hire = Some(HireForm {
        name: "팥".into(),
        id: "ssuk".into(),
        role: "개발자".into(),
    });
    h.run_steps(2);
    h.get_by_label("이미 있는 아이디예요");
    h.get_by_label("채용하기").click();
    h.run_steps(2);
    assert!(h.state().done.is_empty());
    h.state_mut().shell.hire.as_mut().unwrap().id = "pat".into();
    h.run_steps(2);
    h.get_by_label("채용하기").click();
    h.run_steps(2);
    let hire = Order::Hire {
        id: EmployeeId::new("pat").unwrap(),
        name: "팥".into(),
        role: "개발자".into(),
    };
    let clock_in = Order::ClockIn(EmployeeId::new("pat").unwrap());
    let on = |o| BuildingOrder::On(floor(1), o);
    assert_eq!(h.state().done, [on(hire), on(clock_in)]);
}

/// 화면을 그림 파일로 남김: `DOT_SHOTS=<폴더> cargo test -p dot-app shots -- --ignored`
#[test]
#[ignore = "그림을 눈으로 보려는 것임"]
fn shots() {
    use crate::chat_view::tests::edit_request;
    use dot_core::{
        chat::{Answered, Entry},
        claude::Hook,
        company::{Presence, Why},
        hooks::AskId,
    };
    let dir = PathBuf::from(std::env::var("DOT_SHOTS").unwrap());
    let id = || AskId(uuid::Uuid::new_v4());
    let prompt = |t: &str| Entry::Hook(Hook::Prompt { text: t.into() });
    let said = |id: &str, t: &str| {
        Entry::Hook(Hook::Said {
            message_id: id.into(),
            index: 0,
            done: true,
            delta: t.into(),
        })
    };
    let tool = |id: &str, tool: &str, target: &str| {
        Entry::Hook(Hook::ToolStarted {
            id: id.into(),
            tool: tool.into(),
            target: target.into(),
        })
    };
    let done = |id: &str| Entry::Hook(Hook::ToolFinished { id: id.into() });
    let old = id();
    let mut talk = vec![
        prompt("결제 재시도 때 중복 결제가 안 되게 막아 줘"),
        tool("1", "Read", "retry.ts"),
        done("1"),
        tool("2", "Bash", "npm test"),
        done("2"),
        said(
            "a",
            "원인을 찾았어요. 재시도하기 전에 이미 결제됐는지 확인하지 않고 있어요.\n확인하는 줄을 하나 넣으면 막을 수 있어요.",
        ),
        edit_request(old),
        Entry::Answered {
            id: old,
            answer: Answered::Denied {
                message: Some("테스트부터 써 줘".into()),
            },
        },
        prompt("좋아, 그렇게 고쳐 줘"),
        tool("3", "Edit", "calc.py"),
        edit_request(id()),
    ];
    let mut card = desk(&talk);
    card.presence = Presence::Waiting;
    talk.truncate(6);
    let mut failed = desk(&talk);
    failed.presence = Presence::Trouble;
    failed.failed = Some("No conversation found with session ID: 8f14e45f".into());
    let mut screen = desk(&talk);
    screen.screen = ScreenWish::Open {
        why: Why::FirstStart,
    };
    for (name, d) in [("card", card), ("failed", failed), ("screen", screen)] {
        for size in [[1280.0, 800.0], [800.0, 600.0]] {
            let mut h = show(building(1, d.clone()));
            h.set_size(size.into());
            h.run_steps(8);
            let file = format!("{name}-{}.png", size[0]);
            h.render().unwrap().save(dir.join(file)).unwrap();
        }
    }
    for hire in [true, false] {
        let mut h = show(building(1, desk(&[])));
        let word = if hire { "채용" } else { "회사 정보" };
        h.get_by_label(word).click();
        h.run_steps(4);
        let file = format!("dialog-{hire}.png");
        h.render().unwrap().save(dir.join(file)).unwrap();
    }
}
