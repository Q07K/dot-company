use super::*;
use crate::chat_view::tests::desk;
use dot_core::{
    building::{Floor, FloorView, Stage, ToolTerminal, ToolsView, User},
    company::CoreState,
    employee::{Job, Profile},
    tools::{
        Fit, LocalModel, ModelState, OwnTool, Setup, States, ToolId, ToolOrder, ToolState, Tools,
    },
};
use eframe::egui::{Event, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};

pub(crate) fn floor(n: u32) -> FloorId {
    format!("0000000{n}").try_into().unwrap()
}

/// 앱에 든 테마들.
pub(crate) fn themes() -> Vec<std::sync::Arc<dot_core::themes::Theme>> {
    let none = PathBuf::from("no such folder");
    dot_core::themes::Closet::open(none, |_| None)
        .all()
        .to_vec()
}

pub(crate) fn building(at: u32, desk: Desk) -> BuildingView {
    let view = |number: u32, name: &str, waiting| FloorView {
        floor: Floor {
            id: floor(number),
            number,
            closed: false,
        },
        name: name.into(),
        // `shots`를 다른 테마로도 그려 볼 수 있게 함
        theme: std::env::var("DOT_THEME").unwrap_or_default(),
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
                jobs: Job::basics(),
                former: vec![],
                waiting: 0,
                core: CoreState::Ready,
                save_error: None,
                meetings: vec![],
            },
        )),
        tools: Default::default(),
        themes: themes(),
        closet: r"D:\data\themes".into(),
    }
}

/// 채팅이 없는 화면들.
pub(super) fn empty_views() -> Vec<(&'static str, BuildingView)> {
    let empty = BuildingView {
        floors: vec![],
        at: None,
        here: None,
        tools: Default::default(),
        themes: themes(),
        closet: r"D:\data\themes".into(),
    };
    let mut nobody = building(1, desk(&[]));
    nobody.here.as_mut().unwrap().1.desks.clear();
    let mut opening = building(1, desk(&[]));
    opening.here = None;
    opening.floors[0].opening = true;
    let mut broken = building(1, desk(&[]));
    broken.here = None;
    broken.floors[0].broken = Some("herdr-core를 찾지 못했어요".into());
    vec![
        ("no-company", empty),
        ("no-employee", nobody),
        ("opening", opening),
        ("broken", broken),
    ]
}

/// 시험 도구는 바탕을 칠해 주지만 진짜 창은 칠하지 않음. 진짜 창과 같게 함.
fn like_window(ctx: &eframe::egui::Context) {
    crate::theme::set(ctx);
    ctx.all_styles_mut(|s| s.visuals.panel_fill = eframe::egui::Color32::TRANSPARENT);
}

/// 그림과 상관없이 화면 구석까지 불투명한 바탕이 있는지.
fn covered<T>(h: &Harness<'static, T>) -> bool {
    // 시험 도구가 두는 바깥 여백은 뺌
    let area = h.ctx.content_rect().shrink(10.0);
    h.output().shapes.iter().any(|s| match &s.shape {
        eframe::egui::Shape::Rect(r) => {
            r.brush.is_none() && r.fill.is_opaque() && r.rect.contains_rect(area)
        }
        _ => false,
    })
}

#[test]
fn empty_screens_have_a_background() {
    for (name, view) in empty_views() {
        assert!(covered(&show(view)), "{name}");
    }
    let mut h = Harness::builder()
        .with_context_setup(like_window)
        .build_ui(|ui| notice(ui, "건물 문을 여는 중이에요"));
    h.run_steps(2);
    assert!(covered(&h));
}

pub(super) struct S {
    pub(super) shell: Shell,
    pub(super) view: BuildingView,
    pub(super) done: Vec<BuildingOrder>,
}

pub(super) fn show(view: BuildingView) -> Harness<'static, S> {
    // 채팅을 열어 둔 채로 시작함
    let mut shell = Shell::default();
    for n in [1, 2] {
        let id = EmployeeId::new("ssuk").unwrap();
        shell.chosen.insert(floor(n), id);
    }
    let state = S {
        shell,
        view,
        done: vec![],
    };
    let mut h = Harness::builder()
        .with_size([1000.0, 700.0])
        .with_step_dt(0.1)
        .with_context_setup(like_window)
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
fn hire_picks_a_free_id_and_opens_the_chat() {
    let mut taken = desk(&[]);
    taken.employee.id = EmployeeId::new("staff-1").unwrap();
    let mut h = show(building(1, taken));
    h.get_by_label("새 직원 채용").click();
    h.run_steps(3);
    h.get_by_label("채용하고 출근").click();
    h.run_steps(2);
    let id = EmployeeId::new("staff-2").unwrap();
    let hire = Order::Hire {
        id: id.clone(),
        profile: Profile {
            name: "팥".into(),
            look: 1,
            role: "개발자".into(),
            ..Profile::default()
        },
    };
    let on = |o| BuildingOrder::On(floor(1), o);
    assert_eq!(h.state().done, [on(hire), on(Order::ClockIn(id.clone()))]);
    assert_eq!(h.state().shell.chosen[&floor(1)], id);
}

#[test]
fn first_company_can_be_opened_without_a_dialog() {
    let mut h = show(empty_views().remove(0).1);
    for (name, text) in [
        ("일할 폴더", r"D:\work\dotori"),
        ("회사 이름", "도토리상점"),
    ] {
        h.get_by_role_and_label(Role::TextInput, name).focus();
        h.run_steps(2);
        h.event(Event::Text(text.into()));
        h.run_steps(2);
    }
    h.get_by_label("들이기").click();
    h.run_steps(2);
    let order = BuildingOrder::MoveIn {
        name: "도토리상점".into(),
        folder: r"D:\work\dotori".into(),
    };
    assert_eq!(h.state().done, [order]);
}

#[test]
fn no_dialog_after_the_first_company_moves_in() {
    let mut h = show(empty_views().remove(0).1);
    for name in ["일할 폴더", "회사 이름"] {
        h.get_by_role_and_label(Role::TextInput, name).focus();
        h.run_steps(2);
        h.event(Event::Text("도토리".into()));
        h.run_steps(2);
    }
    h.get_by_label("들이기").click();
    h.run_steps(2);
    assert_eq!(h.state().done.len(), 1);
    h.state_mut().view = empty_views().remove(2).1;
    h.run_steps(3);
    h.get_by_label("문을 여는 중이에요");
    assert!(h.query_by_label("그만두기").is_none());
}

#[test]
fn no_dialog_after_the_first_hire() {
    let mut h = show(empty_views().remove(1).1);
    h.get_by_label("채용하고 출근").click();
    h.run_steps(2);
    let mut first = desk(&[]);
    first.employee.id = EmployeeId::new("staff-1").unwrap();
    h.state_mut().view = building(1, first);
    h.run_steps(3);
    h.get_by_role(Role::MultilineTextInput);
    assert!(h.query_by_label("그만두기").is_none());
}

#[test]
fn chat_can_be_made_larger_and_smaller() {
    let mut h = show(building(1, desk(&[])));
    h.set_size([1280.0, 800.0].into());
    h.run_steps(3);
    let wide = |h: &Harness<'static, S>| h.get_by_role(Role::MultilineTextInput).rect().width();
    let small = wide(&h);
    h.get_by_label("크게 보기").click();
    h.run_steps(3);
    assert!(wide(&h) > small + 200.0);
    h.get_by_label("작게 보기").click();
    h.run_steps(3);
    assert_eq!(wide(&h), small);
}

#[test]
fn announcement_is_sent_once() {
    let mut h = show(building(1, desk(&[])));
    h.get_by_label("전체 공지").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::MultilineTextInput, "공지할 말")
        .focus();
    h.run_steps(2);
    h.event(Event::Text("오늘은 커밋하지 마세요".into()));
    h.run_steps(2);
    h.get_by_label("공지하기").click();
    h.run_steps(3);
    let order = Order::Announce {
        text: "오늘은 커밋하지 마세요".into(),
        later: false,
    };
    assert_eq!(h.state().done, [BuildingOrder::On(floor(1), order)]);
    assert!(h.query_by_label("공지하기").is_none());
}

#[test]
fn announcement_says_when_absent_staff_will_not_hear_it() {
    let mut h = show(busy_company());
    h.get_by_label("전체 공지").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("출근할 때 받아요").is_none());
    assert!(h.query_by_label("퇴근한 직원 1명은 받지 못해요").is_some());
    h.get_by_label("다음에 출근하는 직원에게도 알리기").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("출근할 때 받아요").is_some());
}

#[test]
fn person_in_the_office_opens_the_chat() {
    let mut h = show(building(1, desk(&[])));
    h.get_by_label("사무실로").click();
    h.run_steps(3);
    assert!(h.query_by_role(Role::MultilineTextInput).is_none());
    h.get_by_label("쑥 자리").click();
    h.run_steps(3);
    h.get_by_role(Role::MultilineTextInput);
}

#[test]
fn empty_desk_opens_the_hire_form() {
    let mut h = show(building(1, desk(&[])));
    h.get_by_label("사무실로").click();
    h.run_steps(3);
    h.get_by_label("빈 책상").click();
    h.run_steps(3);
    h.get_by_label("채용하고 출근");
}

#[test]
fn suggested_name_is_not_used_twice() {
    let mut one = desk(&[]);
    one.employee.name = "팥".into();
    let mut view = building(1, one).here.unwrap().1;
    assert_eq!(staff_view::newcomer(&view).name, "메밀");
    // 앞사람이 나가 사람 수가 줄어도 남은 직원과 같은 얼굴을 권하지 않음
    view.desks[0].employee.look = Some(1);
    assert_eq!(staff_view::newcomer(&view).look, 2);
}

#[test]
fn id_of_a_fired_employee_is_not_used_again() {
    let mut view = building(1, desk(&[])).here.unwrap().1;
    view.former = vec![EmployeeId::new("staff-1").unwrap()];
    assert_eq!(staff_view::free_id(&view).as_str(), "staff-2");
}

#[test]
fn face_follows_the_employee_when_someone_leaves() {
    let mut desks = busy_company().here.unwrap().1.desks;
    let looks = |desks: &[Desk]| -> Vec<_> {
        let all = office_view::places(desks, None);
        all.iter().map(|p| p.look).collect()
    };
    let before = looks(&desks);
    desks.remove(0);
    assert_eq!(looks(&desks), before[1..]);
}

#[test]
fn floor_sign_does_not_cover_the_company_name() {
    let h = show(building(1, desk(&[])));
    let sign = h.get_by_label("1층").rect();
    assert!(sign.right() <= h.get_by_label("도토리상점").rect().left());
}

/// 여러 상태의 직원이 있는 회사.
pub(super) fn busy_company() -> BuildingView {
    let ask = crate::chat_view::tests::edit_request(dot_core::hooks::AskId(uuid::Uuid::new_v4()));
    let said = dot_core::chat::Entry::Hook(dot_core::claude::Hook::Said {
        message_id: "a".into(),
        index: 0,
        done: true,
        delta: "# 결제 재시도 분리를 끝냈어요\n## 한 일\n- 모듈을 나눔\n## 확인한 것\n- 확인함: 시험 38개\n## 다음 할 일\n없음".into(),
    });
    let stopped = dot_core::chat::Entry::Hook(dot_core::claude::Hook::Stopped { last: None });
    let busy = |t: &str| Presence::Working {
        doing: Some(t.into()),
    };
    let staff = [
        ("민트", "개발자", Presence::Done),
        ("팥", "개발자", Presence::Waiting),
        ("메밀", "개발자", busy("고치기 refund.ts")),
        ("콩", "조사원", Presence::Idle),
        ("호두", "개발자", busy("명령 npm test")),
        ("보리", "기획자", Presence::Idle),
        ("두부", "기획자", Presence::Out),
    ];
    let mut view = building(1, desk(&[]));
    let desks = staff.into_iter().enumerate().map(|(n, (name, role, p))| {
        let entries = match p {
            Presence::Waiting => vec![ask.clone()],
            Presence::Done => vec![said.clone(), stopped.clone()],
            _ => vec![],
        };
        let mut d = desk(&entries);
        d.employee.id = EmployeeId::new(&format!("staff-{n}")).unwrap();
        (d.employee.name, d.employee.role) = (name.into(), role.into());
        d.employee.look = Some(n);
        d.presence = p;
        d
    });
    view.here.as_mut().unwrap().1.desks = desks.collect();
    view
}

#[test]
fn finished_employee_comes_to_my_seat() {
    use crate::art::Place;
    let view = busy_company();
    let mut desks = view.here.unwrap().1.desks;
    // 한 사람씩 옴
    desks[4].presence = Presence::Done;
    let places: Vec<_> = office_view::places(&desks, None)
        .iter()
        .map(|p| p.place)
        .collect();
    let seats = [
        Place::Report,
        Place::Desk(1),
        Place::Desk(2),
        Place::Rest(0),
        Place::Desk(4),
        Place::Rest(1),
    ];
    assert_eq!(places, seats);
}

#[test]
fn waiting_employee_is_listed_first() {
    let mut d = desk(&[crate::chat_view::tests::edit_request(
        dot_core::hooks::AskId(uuid::Uuid::new_v4()),
    )]);
    d.presence = Presence::Waiting;
    let mut h = show(building(1, d));
    h.get_by_label("사무실로").click();
    h.run_steps(3);
    h.get_by_label("나를 기다리는 일 1");
    // 허락은 채팅에서 내용을 보고 누름
    assert!(h.query_by_label("허용").is_none());
    h.get_by_label("서류 보기").click();
    h.run_steps(3);
    h.get_by_label("허용");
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
    super::theme_tests::draw(&dir);
    if std::env::var_os("DOT_ONLY_THEMES").is_some() {
        return;
    }
    super::report_tests::draw(&dir);
    super::inbox_tests::draw(&dir);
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
    let done = |id: &str| {
        Entry::Hook(Hook::ToolFinished {
            id: id.into(),
            worked: Some(true),
        })
    };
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
    for typed in ["/", "/no", "/release-note ", "/없는것"] {
        for size in [[1280.0, 800.0], [800.0, 600.0]] {
            let mut h = commands(typed);
            h.set_size(size.into());
            h.run_steps(8);
            let word = typed.trim_matches(['/', ' ']);
            let file = format!("commands-{word}-{}.png", size[0]);
            h.render().unwrap().save(dir.join(file)).unwrap();
        }
    }
    for (name, view) in empty_views() {
        let mut h = show(view);
        h.run_steps(4);
        let file = format!("empty-{name}.png");
        h.render().unwrap().save(dir.join(file)).unwrap();
    }
    for size in [[1280.0, 800.0], [1920.0, 1040.0], [800.0, 600.0]] {
        let mut h = show(busy_company());
        h.set_size(size.into());
        h.run_steps(8);
        let file = format!("office-{}.png", size[0]);
        h.render().unwrap().save(dir.join(file)).unwrap();
    }
    let mut h = show(busy_company());
    h.get_by_label("전체 공지").click();
    h.run_steps(4);
    h.render().unwrap().save(dir.join("news.png")).unwrap();
    for (name, mut h) in rooms() {
        h.render()
            .unwrap()
            .save(dir.join(format!("{name}.png")))
            .unwrap();
    }
    let more = super::account_tests::account_screens();
    for (name, mut h) in tool_rooms().into_iter().chain(more) {
        for size in [[1280.0, 800.0], [800.0, 600.0]] {
            h.set_size(size.into());
            h.run_steps(4);
            let file = format!("{name}-{}.png", size[0]);
            h.render().unwrap().save(dir.join(file)).unwrap();
        }
    }
    for (name, mut h) in super::staff_tests::staff_rooms() {
        for size in [[1280.0, 800.0], [800.0, 600.0]] {
            h.set_size(size.into());
            h.run_steps(4);
            if name.contains("job") {
                // 좁은 창에서는 가운데 칸의 맨 아래에 있음
                h.get_by_label("직무 지우기").scroll_to_me();
                h.run_steps(30);
            }
            let file = format!("{name}-{}.png", size[0]);
            h.render().unwrap().save(dir.join(file)).unwrap();
        }
    }
    let mut h = hire_dialog();
    h.get_by_label("Codex").click();
    h.run_steps(3);
    h.render()
        .unwrap()
        .save(dir.join("hire-tools.png"))
        .unwrap();
    for hire in [true, false] {
        let mut h = show(building(1, desk(&[])));
        if hire {
            h.state_mut().shell.chosen.clear();
            h.run_steps(2);
        }
        let word = if hire {
            "새 직원 채용"
        } else {
            "회사 정보"
        };
        h.get_by_label(word).click();
        h.run_steps(4);
        let file = format!("dialog-{hire}.png");
        h.render().unwrap().save(dir.join(file)).unwrap();
    }
}

/// 직접 만든 명령도 있는 직원에게 말을 치다 만 채팅.
pub(super) fn commands(typed: &str) -> Harness<'static, S> {
    use dot_core::commands::Command;
    let mut d = desk(&[]);
    let mut all = d.commands.to_vec();
    let own = |name: &str, about: &str| Command {
        name: name.into(),
        about: about.into(),
        mine: true,
        ..Command::default()
    };
    all.push(own("/release-note", "이번 배포의 릴리스 노트를 써 줌"));
    all.push(own(
        "/product-management:synthesize-research",
        "Synthesize user research from interviews, surveys, and feedback into structured insights",
    ));
    d.commands = std::sync::Arc::new(all);
    let mut h = show(building(1, d));
    h.get_by_label("/ 명령").click();
    h.run_steps(3);
    h.event(Event::Text(typed.trim_start_matches('/').into()));
    h.run_steps(3);
    h
}

#[test]
fn opening_the_list_asks_the_tool_of_that_floor() {
    let h = commands("/");
    let asked = h.state().done.iter().filter_map(|o| match o {
        BuildingOrder::Commands(f, t) => Some((f.clone(), t.clone())),
        _ => None,
    });
    let here = h.state().view.floors[0].floor.id.clone();
    assert_eq!(asked.collect::<Vec<_>>(), [(here, ToolId::Claude)]);
}

// ---------------------------------------------------------------- 회의실

/// 직원 말고도 회의가 있는 회사. 콩과 보리가 회의함.
pub(super) fn with_meeting(says: &[&str]) -> BuildingView {
    let mut v = busy_company();
    let here = &mut v.here.as_mut().unwrap().1;
    let person = |n: usize| {
        let e = &here.desks[n].employee;
        dot_core::meeting::Person::new(e.id.clone(), e.name.clone(), e.role.clone())
    };
    let topic = "결제 모듈을 고쳐 쓸지 새로 짤지 검토해 줘.\n이번 주에 배포해야 해.";
    let mut m = Meeting::new(1, topic.into(), vec![person(3), person(5)], 2);
    for (n, text) in says.iter().enumerate() {
        if n == 2 {
            m.say("중복 결제는 꼭 막아야 해".into());
        }
        let (to, prompt) = m.give().unwrap();
        m.prompted(&to, &prompt);
        m.stopped(&to, Some(text));
    }
    if m.is_open() {
        let (to, prompt) = m.give().unwrap();
        m.prompted(&to, &prompt);
    }
    here.meetings = vec![std::sync::Arc::new(m)];
    v
}

const SAYS: [&str; 5] = [
    "고쳐 쓰는 쪽이 안전해요. 새로 짜면 2주가 걸려요.\n[더 논의]",
    "이번 주 배포가 목표면 범위부터 줄이면 좋겠어요.\n[동의]",
    "그럼 재시도만 분리하고, 중복 결제 시험을 먼저 넣는 걸 제안해요.\n[동의]",
    "좋아요. 시험 환경이 있는지는 아직 확인하지 않았어요.\n[더 논의]",
    "# 고쳐 쓰고, 재시도만 따로 떼어 낸다\n## 검토 결과\n- 새로 짜면 2주가 걸려 이번 주 배포에 맞지 않음\n- 재시도만 분리하면 바뀌는 파일이 적음\n## 갈린 의견\n없음\n## 걱정되는 점\n- 결제사 시험 환경이 있는지 **확인하지 않음**\n## 정해 주세요\n- 재시도는 몇 번까지 할까요? 3번을 추천해요\n## 다음 할 일\n- 중복 결제 시험부터 추가",
];

pub(super) fn rooms() -> Vec<(&'static str, Harness<'static, S>)> {
    let enter = |v: BuildingView| {
        let mut h = show(v);
        h.state_mut().shell.chosen.clear();
        h.run_steps(2);
        h.get_by_role_and_label(Role::Button, "회의실").click();
        h.run_steps(5);
        h
    };
    // 넓은 창에서 회의 중인 사무실
    let mut office = show(with_meeting(&SAYS[..3]));
    office.set_size([1600.0, 900.0].into());
    office.state_mut().shell.chosen.clear();
    office.run_steps(5);
    vec![
        ("room-office", office),
        ("room-call", enter(busy_company())),
        ("room-talk", enter(with_meeting(&SAYS[..3]))),
        ("room-report", enter(with_meeting(&SAYS))),
    ]
}

/// 회의가 끝나 보고서가 온 회사.
pub(super) fn done_meeting() -> BuildingView {
    with_meeting(&SAYS)
}

fn chair(h: &Harness<'static, S>) -> Order {
    let [BuildingOrder::On(_, o)] = &h.state().done[..] else {
        panic!("{:?}", h.state().done)
    };
    o.clone()
}

#[test]
fn calling_a_meeting_sends_topic_and_people() {
    let mut h = rooms().remove(1).1;
    h.set_size([1000.0, 1000.0].into());
    h.run_steps(3);
    h.get_by_role_and_label(Role::MultilineTextInput, "전달할 내용")
        .focus();
    h.run_steps(2);
    h.event(Event::Text("결제를 검토해 줘".into()));
    h.run_steps(2);
    // 일하는 중인 직원은 부르지 않음
    for name in ["메밀", "콩", "두부"] {
        h.get_by_role_and_label(Role::CheckBox, name).click();
        h.run_steps(3);
    }
    h.get_by_label("보고서는 콩 직원이 정리해요");
    h.get_by_label("소집하기").click();
    h.run_steps(3);
    let desks = &h.state().view.here.as_ref().unwrap().1.desks;
    let people = vec![desks[3].employee.id.clone(), desks[6].employee.id.clone()];
    let order = Order::Meet {
        topic: "결제를 검토해 줘".into(),
        people,
        limit: 5,
    };
    assert_eq!(chair(&h), order);
}

#[test]
fn opinion_goes_to_the_meeting() {
    let mut h = rooms().remove(2).1;
    assert!(h.query_by_label_contains("보리 직원 차례예요").is_some());
    h.get_by_role(Role::MultilineTextInput).focus();
    h.run_steps(2);
    h.event(Event::Text("보안도 봐 줘".into()));
    h.run_steps(2);
    h.get_by_label("전달").click();
    h.run_steps(3);
    let say = dot_core::company::Chair::Say("보안도 봐 줘".into());
    assert_eq!(chair(&h), Order::Chair(say));
}

#[test]
fn ending_without_a_report_asks_first() {
    let mut h = rooms().remove(2).1;
    h.get_by_label("회의 끝내기").click();
    h.run_steps(3);
    assert!(h.state().done.is_empty());
    h.get_by_label("그냥 끝내기").click();
    h.run_steps(3);
    assert_eq!(chair(&h), Order::Chair(dot_core::company::Chair::End));
}

#[test]
fn report_waits_for_me_and_can_be_confirmed() {
    let mut h = show(with_meeting(&SAYS));
    h.state_mut().shell.chosen.clear();
    h.run_steps(3);
    h.get_by_label("보고서 보기").click();
    h.run_steps(5);
    h.get_by_label("고쳐 쓰고, 재시도만 따로 떼어 낸다");
    h.get_by_label_contains("3번을 추천해요");
    h.get_by_label("확인했어요").click();
    h.run_steps(3);
    assert_eq!(chair(&h), Order::ReadReport(1));
}

#[test]
fn writer_brings_the_report_to_my_desk() {
    let v = with_meeting(&SAYS);
    let view = &v.here.as_ref().unwrap().1;
    let places = office_view::places(&view.desks, Some(&view.meetings[0]));
    let at = |n: usize| places.iter().find(|p| p.desk == n).unwrap().place;
    assert_eq!(at(3), crate::art::Place::Report);
    let v = with_meeting(&SAYS[..3]);
    let view = &v.here.as_ref().unwrap().1;
    let places = office_view::places(&view.desks, Some(&view.meetings[0]));
    let at = |n: usize| places.iter().find(|p| p.desk == n).unwrap().place;
    assert_eq!(
        (at(3), at(5)),
        (crate::art::Place::Meet(0), crate::art::Place::Meet(1))
    );
}

// ---------------------------------------------------------------- 도구실

/// Claude Code는 되고 Codex는 로그인이 필요한 컴퓨터.
pub(super) fn with_tools(mut view: BuildingView) -> BuildingView {
    let works = ModelState {
        names: Ok(vec!["qwen3-coder".into()]),
        claude: Fit::Works,
        codex: Fit::NoDoor,
    };
    let mut good = LocalModel::new("집 서버", "http://localhost:8000", "qwen3-coder").unwrap();
    good.checked = Some(works);
    let mut weak = LocalModel::new("작은 모델", "http://localhost:11434", "gemma3:4b").unwrap();
    weak.checked = Some(ModelState {
        names: Ok(vec!["gemma3:4b".into()]),
        claude: Fit::NoTools,
        codex: Fit::NoTools,
    });
    let own = OwnTool::new("내 도구", "my-tool --chat");
    let state = |program: Option<&str>, version: Option<&str>, login| ToolState {
        program: program.map(Into::into),
        version: version.map(Into::into),
        login,
    };
    let states = States {
        tools: [
            (
                ToolId::Claude,
                state(Some(r"C:\tools\claude.exe"), Some("2.1.318"), Some(true)),
            ),
            (
                ToolId::Codex,
                state(Some(r"C:\tools\codex.cmd"), Some("0.170.0"), Some(false)),
            ),
            (ToolId::Own(own.id.clone()), state(None, None, None)),
        ]
        .into(),
        herdr: Some("0.1.23".into()),
        git: Some("2.51.0.windows.1".into()),
    };
    let user = |name: &str, tool, look, presence| User {
        tool,
        model: None,
        floor: 1,
        look,
        name: name.into(),
        role: "개발자".into(),
        presence,
    };
    let busy = Presence::Working { doing: None };
    view.tools = ToolsView {
        users: vec![
            user("민트", ToolId::Claude, 0, Presence::Done),
            user("팥", ToolId::Claude, 1, Presence::Waiting),
            user("메밀", ToolId::Codex, 2, busy),
        ],
        tools: Tools {
            own: vec![own],
            models: vec![good, weak],
            ..Tools::default()
        }
        .into(),
        states: states.into(),
        accounts: super::account_tests::accounts(),
        ..ToolsView::default()
    };
    view
}

fn tool_room() -> Harness<'static, S> {
    let mut h = show(with_tools(busy_company()));
    h.get_by_label("도구실").click();
    h.run_steps(3);
    h
}

pub(super) fn tool_rooms() -> Vec<(&'static str, Harness<'static, S>)> {
    let click = |names: &[&str]| {
        let mut h = tool_room();
        for n in names {
            h.get_by_label(n).click();
            h.run_steps(3);
        }
        h
    };
    let mut login = click(&["Codex · 로그인 필요"]);
    login.state_mut().view.tools.terminal = Some(ToolTerminal {
        number: 1,
        tool: ToolId::Codex,
        login: true,
        stage: Stage::Open,
    });
    login.run_steps(3);
    vec![
        ("tool-claude", tool_room()),
        ("tool-codex", click(&["Codex · 로그인 필요"])),
        ("tool-own", click(&["내 도구 · 없음"])),
        ("tool-new", click(&["다른 도구 연결"])),
        ("tool-model", click(&["집 서버 · 됨"])),
        ("tool-weak", click(&["작은 모델 · 쓸 수 없음"])),
        ("tool-new-model", click(&["내 모델 등록"])),
        ("tool-login", login),
    ]
}

fn tool_orders(h: &Harness<'static, S>) -> Vec<ToolOrder> {
    let all = h.state().done.iter();
    all.map(|o| match o {
        BuildingOrder::Tool(t) => t.clone(),
        o => panic!("{o:?}"),
    })
    .collect()
}

fn write(h: &mut Harness<'static, S>, name: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, name).focus();
    h.run_steps(2);
    h.event(Event::Text(text.into()));
    h.run_steps(2);
}

#[test]
fn tool_room_opens_without_any_company() {
    let mut h = show(with_tools(empty_views().remove(0).1));
    h.get_by_label("도구실").click();
    h.run_steps(3);
    h.get_by_label("연결한 도구");
    h.get_by_label("사무실").click();
    h.run_steps(3);
    assert!(h.query_by_label("연결한 도구").is_none());
}

#[test]
fn login_is_asked_from_the_tool_that_needs_it() {
    let mut h = tool_room();
    assert!(h.query_by_label("로그인하기").is_none());
    h.get_by_label("Codex · 로그인 필요").click();
    h.run_steps(3);
    h.get_by_label("로그인하기").click();
    h.run_steps(2);
    let open = ToolOrder::Open {
        tool: ToolId::Codex,
        login: true,
    };
    assert_eq!(tool_orders(&h), [open]);
}

#[test]
fn tool_setup_can_be_changed() {
    let mut h = tool_room();
    h.get_by_label("다음에 출근하는 직원부터 적용돼요")
        .scroll_to_me();
    h.run_steps(30);
    h.get_by_label("매번 묻기").click();
    h.run_steps(2);
    write(&mut h, "모델 이름", "opus");
    h.get_by_label("저장").click();
    h.run_steps(2);
    let always = Setup {
        ask_always: true,
        ..Setup::default()
    };
    let model = Setup {
        model: Some("opus".into()),
        ..Setup::default()
    };
    let set = |s| ToolOrder::Setup(ToolId::Claude, s);
    assert_eq!(tool_orders(&h), [set(always), set(model)]);
}

#[test]
fn model_can_be_registered() {
    let mut h = tool_room();
    h.get_by_label("내 모델 등록").click();
    h.run_steps(3);
    write(&mut h, "이름", "새 서버");
    write(&mut h, "주소", "http://localhost:8000/v1");
    write(&mut h, "모델 이름", "glm");
    h.get_by_label("등록하고 확인").click();
    h.run_steps(2);
    let add = ToolOrder::AddModel {
        name: "새 서버".into(),
        address: "http://localhost:8000/v1".into(),
        model: "glm".into(),
    };
    assert_eq!(tool_orders(&h), [add]);
    // 거절되면 쓰던 것이 남아 있어야 함
    h.get_by_label("등록하고 확인");
    let mut view = h.state().view.clone();
    let mut tools = (*view.tools.tools).clone();
    let m = LocalModel::new("새 서버", "http://localhost:8000", "glm").unwrap();
    tools.models.push(m);
    view.tools.tools = tools.into();
    h.state_mut().view = view;
    h.run_steps(3);
    assert!(h.query_by_label("등록하고 확인").is_none());
    h.get_by_label("glm · http://localhost:8000");
}

fn hire_dialog() -> Harness<'static, S> {
    let mut h = show(with_tools(busy_company()));
    h.get_by_label("새 직원 채용").click();
    h.run_steps(3);
    h
}

fn hired(h: &Harness<'static, S>) -> (ToolId, Option<String>) {
    match &h.state().done[0] {
        BuildingOrder::On(_, Order::Hire { profile: p, .. }) => (p.tool.clone(), p.model.clone()),
        o => panic!("{o:?}"),
    }
}

#[test]
fn hire_with_my_own_model() {
    let mut h = hire_dialog();
    super::account_tests::choose(&mut h, "모델", "내 모델 · 집 서버");
    h.get_by_label("채용하고 출근").click();
    h.run_steps(2);
    let id = h.state().view.tools.tools.models[0].id.clone();
    assert_eq!(hired(&h), (ToolId::Claude, Some(id)));
}

#[test]
fn tool_that_needs_login_cannot_be_hired_with() {
    let mut h = hire_dialog();
    h.get_by_label("Codex").click();
    h.run_steps(2);
    h.get_by_label_contains("로그인이 필요해요");
    h.get_by_label("채용하고 출근").click();
    h.run_steps(2);
    assert_eq!(h.state().done, []);
    h.get_by_label("도구실에서 보기").click();
    h.run_steps(3);
    h.get_by_label("로그인하기");
}

#[test]
fn model_that_does_not_fit_the_tool_is_let_go() {
    let mut h = hire_dialog();
    super::account_tests::choose(&mut h, "모델", "내 모델 · 집 서버");
    // 이 서버는 Codex와 말할 줄 모름
    h.get_by_label("Codex").click();
    h.run_steps(2);
    h.get_by_label("Claude Code").click();
    h.run_steps(2);
    h.get_by_label("채용하고 출근").click();
    h.run_steps(2);
    assert_eq!(hired(&h), (ToolId::Claude, None));
}

#[test]
fn employee_of_an_unanswering_tool_cannot_be_called_to_a_meeting() {
    let mut view = busy_company();
    let desks = &mut view.here.as_mut().unwrap().1.desks;
    desks[3].employee.tool = ToolId::Own("mine".into());
    let mut h = show(view);
    h.get_by_label("회의실").click();
    h.run_steps(3);
    h.get_by_label("회의에 못 불러요");
}

#[test]
fn other_tools_can_be_seen_while_a_terminal_is_open() {
    let mut h = tool_rooms().pop().unwrap().1;
    h.get_by_label("닫기");
    h.get_by_label("Claude Code · 됨").click();
    h.run_steps(3);
    assert!(h.query_by_label("닫기").is_none());
    h.get_by_label("연결 확인");
    h.get_by_label("Codex · 로그인 필요").click();
    h.run_steps(3);
    h.get_by_label("닫기");
}

#[test]
fn long_versions_stay_clear_of_the_badge() {
    let h = tool_room();
    let git = h.get_by_label_contains("Git (sh").rect();
    let found = h.get_all_by_label("찾음").last().unwrap().rect();
    assert!(git.right() + 4.0 <= found.left(), "{git:?} {found:?}");
}
