use super::tests::*;
use super::*;
use crate::chat_view::tests::desk;
use dot_core::employee::{Job, Profile};
use eframe::egui::{Event, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};

type H = Harness<'static, S>;

/// 인사팀에 들어감.
pub(super) fn staff(view: BuildingView) -> H {
    let mut h = show(view);
    h.set_size([1280.0, 800.0].into());
    h.get_by_label("인사팀").click();
    h.run_steps(4);
    h
}

fn company() -> BuildingView {
    let mut v = with_tools(busy_company());
    let desks = &mut v.here.as_mut().unwrap().1.desks;
    for (n, dept) in [(0, "개발팀"), (1, "개발팀"), (3, "조사팀")] {
        desks[n].employee.dept = dept.into();
    }
    v
}

fn click(h: &mut H, name: &str) {
    // 상태 꼬리표에도 버튼과 같은 글이 있음
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(4);
}

fn open(names: &[&str]) -> H {
    let mut h = staff(company());
    names.iter().for_each(|n| click(&mut h, n));
    h
}

/// 흔들리지 않는지 보고 그림으로 남길 모습들.
pub(super) fn staff_rooms() -> Vec<(&'static str, H)> {
    let mut nobody = company();
    nobody.here.as_mut().unwrap().1.desks.clear();
    vec![
        ("staff-new", open(&[])),
        ("staff-rest", open(&["콩 · 대기"])),
        ("staff-busy", open(&["메밀 · 일하는 중"])),
        ("staff-fire", open(&["두부 · 퇴근", "해고"])),
        ("staff-job", open(&["콩 · 대기", "고치기"])),
        ("staff-new-job", open(&["새 직무"])),
        ("staff-nobody", staff(nobody)),
    ]
}

fn write(h: &mut H, role: Role, name: &str, text: &str) {
    h.get_by_role_and_label(role, name).focus();
    h.run_steps(2);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
    h.event(Event::Text(text.into()));
    h.run_steps(4);
}

fn orders(h: &H) -> Vec<Order> {
    let all = h.state().done.iter();
    all.map(|o| match o {
        BuildingOrder::On(f, o) if *f == floor(1) => o.clone(),
        o => panic!("{o:?}"),
    })
    .collect()
}

fn id(n: usize) -> EmployeeId {
    EmployeeId::new(&format!("staff-{n}")).unwrap()
}

fn profile_of(h: &H, n: usize) -> Profile {
    let view = &h.state().view.here.as_ref().unwrap().1;
    view.desks[n].employee.profile()
}

fn change(h: &mut H, f: impl FnOnce(&mut View)) {
    f(&mut h.state_mut().view.here.as_mut().unwrap().1);
    h.run_steps(4);
}

#[test]
fn there_is_no_staff_room_without_a_company() {
    let mut h = open(&[]);
    h.state_mut().view = empty_views().remove(0).1;
    h.run_steps(4);
    assert!(h.query_by_label("인사팀").is_none());
    h.get_by_label("회사 문을 열어요");
    assert_eq!(h.state().shell.place, Place::Office);
}

#[test]
fn only_staff_of_this_floor_are_listed() {
    let mut h = open(&[]);
    h.get_by_label("콩 · 대기");
    h.state_mut().view = building(2, desk(&[]));
    h.run_steps(4);
    assert!(h.query_by_label("콩 · 대기").is_none());
    h.get_by_label("쑥 · 대기");
}

#[test]
fn list_can_show_only_those_at_work() {
    let mut h = open(&[]);
    h.get_by_label("두부 · 퇴근");
    click(&mut h, "출근 6");
    assert!(h.query_by_label("두부 · 퇴근").is_none());
    h.get_by_label("콩 · 대기");
    click(&mut h, "전체 7");
    h.get_by_label("두부 · 퇴근");
}

#[test]
fn hiring_with_the_first_work_sends_it_after_the_start() {
    let mut h = open(&["기획자", "결재 기준: 매번 묻기", "개발팀"]);
    write(&mut h, Role::TextInput, "이름", "모카");
    write(
        &mut h,
        Role::MultilineTextInput,
        "첫 업무",
        "재시도를 나눠 줘",
    );
    click(&mut h, "채용하고 출근");
    let new = id(7);
    let profile = Profile {
        name: "모카".into(),
        look: 7,
        role: "기획자".into(),
        dept: "개발팀".into(),
        ask_always: true,
        ..Profile::default()
    };
    let want = [
        Order::Hire {
            id: new.clone(),
            profile,
        },
        Order::ClockIn(new.clone()),
        Order::Say {
            to: new.clone(),
            text: "재시도를 나눠 줘".into(),
        },
    ];
    assert_eq!(orders(&h), want);
    // 출근하면 채팅이 열림
    let shell = &h.state().shell;
    assert_eq!(
        (shell.place, &shell.chosen[&floor(1)]),
        (Place::Office, &new)
    );
}

#[test]
fn registering_only_keeps_the_first_work_in_the_chat() {
    let mut h = open(&[]);
    write(&mut h, Role::MultilineTextInput, "첫 업무", "나중에 할 일");
    click(&mut h, "직원만 등록");
    assert!(matches!(&orders(&h)[..], [Order::Hire { .. }]));
    let shell = &h.state().shell;
    assert_eq!(shell.place, Place::Staff);
    assert_eq!(shell.talks[&(floor(1), id(7))].draft, "나중에 할 일");
}

#[test]
fn face_can_be_changed() {
    let mut h = open(&["모습 바꾸기", "직원만 등록"]);
    let [Order::Hire { profile, .. }] = &orders(&h)[..] else {
        panic!()
    };
    // 7명이 쓰는 0~6 다음의 7을 권하므로 한 번 누르면 8
    assert_eq!(profile.look, 8);
    h.state_mut().done.clear();
}

#[test]
fn employee_can_be_edited() {
    let mut h = open(&["콩 · 대기"]);
    let mut want = profile_of(&h, 3);
    write(&mut h, Role::TextInput, "이름", " 강낭콩 ");
    write(&mut h, Role::TextInput, "부서", "디자인팀");
    super::account_tests::choose(&mut h, "모델", "내 모델 · 집 서버");
    h.get_by_label_contains("새 대화로 시작해요");
    click(&mut h, "저장");
    want.name = "강낭콩".into();
    want.dept = "디자인팀".into();
    want.model = Some(h.state().view.tools.tools.models[0].id.clone());
    let edit = Order::Edit {
        id: id(3),
        profile: want.clone(),
    };
    assert_eq!(orders(&h), [edit]);
    // 저장되면 더 저장할 것이 없음
    change(&mut h, |v| v.desks[3].employee.set(want));
    h.get_by_label_contains("다음 출근부터");
    click(&mut h, "저장");
    assert_eq!(h.state().done.len(), 1);
}

#[test]
fn unsaved_edits_stay_with_their_employee() {
    let mut h = open(&["콩 · 대기"]);
    write(&mut h, Role::TextInput, "부서", "디자인팀");
    click(&mut h, "두부 · 퇴근");
    let dept = |h: &H| h.get_by_role_and_label(Role::TextInput, "부서").value();
    assert_eq!(dept(&h).unwrap_or_default(), "");
    click(&mut h, "콩 · 대기");
    assert_eq!(dept(&h).unwrap(), "디자인팀");
    click(&mut h, "되돌리기");
    assert_eq!(dept(&h).unwrap(), "조사팀");
    assert!(h.state().done.is_empty());
}

#[test]
fn tool_that_needs_login_cannot_be_saved() {
    let mut h = open(&["콩 · 대기", "Codex", "저장"]);
    assert!(h.state().done.is_empty());
    click(&mut h, "도구실에서 보기");
    h.get_by_label("로그인하기");
}

#[test]
fn approval_rule_is_not_offered_for_a_tool_the_app_cannot_tell() {
    let mut h = open(&["콩 · 대기", "내 도구", "결재 기준: 매번 묻기"]);
    h.get_by_label_contains("앱이 정할 수 없어요");
    click(&mut h, "Claude Code");
    assert!(!h.state().shell.staff[&floor(1)].is_dirty(&id(3)));
}

#[test]
fn employee_can_come_leave_and_talk() {
    let mut h = open(&["두부 · 퇴근", "출근"]);
    assert_eq!(orders(&h), [Order::ClockIn(id(6))]);
    h.state_mut().done.clear();
    click(&mut h, "콩 · 대기");
    click(&mut h, "퇴근");
    assert_eq!(orders(&h), [Order::ClockOut(id(3))]);
    click(&mut h, "채팅 열기");
    let shell = &h.state().shell;
    assert_eq!(
        (shell.place, &shell.chosen[&floor(1)]),
        (Place::Office, &id(3))
    );
}

#[test]
fn leaving_in_the_middle_of_work_asks_first() {
    let mut h = open(&["메밀 · 일하는 중"]);
    let first = h.get_by_role_and_label(Role::Button, "퇴근");
    let first = first.rect().center();
    click(&mut h, "퇴근");
    assert!(h.state().done.is_empty());
    assert!(!h.get_by_label("퇴근시키기").rect().contains(first));
    click(&mut h, "퇴근시키기");
    assert_eq!(orders(&h), [Order::ClockOut(id(2))]);
}

#[test]
fn firing_asks_first() {
    let mut h = open(&["두부 · 퇴근"]);
    let first = h.get_by_label("해고").rect().center();
    click(&mut h, "해고");
    assert!(h.state().done.is_empty());
    h.get_by_label_contains("채팅 기록 파일은 남아요");
    // 두 번 눌러도 해고되지 않음
    assert!(!h.get_by_label("해고하기").rect().contains(first));
    click(&mut h, "그만두기");
    click(&mut h, "해고");
    click(&mut h, "해고하기");
    assert_eq!(orders(&h), [Order::Fire(id(6))]);
    change(&mut h, |v| {
        v.desks.pop();
    });
    h.get_by_label("채용 지원서");
}

#[test]
fn question_goes_away_with_the_employee_it_was_about() {
    let mut h = open(&["두부 · 퇴근", "해고", "콩 · 대기"]);
    assert!(h.query_by_label("해고하기").is_none());
    click(&mut h, "두부 · 퇴근");
    assert!(h.query_by_label("해고하기").is_none());
    // 묻는 사이에 일을 시작하면 물음을 거둠
    click(&mut h, "콩 · 대기");
    click(&mut h, "해고");
    change(&mut h, |v| {
        v.desks[3].presence = Presence::Working { doing: None };
    });
    assert!(h.query_by_label("해고하기").is_none());
    h.get_by_label_contains("해고할 수 없어요");
}

#[test]
fn employee_at_work_or_in_a_meeting_cannot_be_fired() {
    for view in [company(), with_meeting(&[])] {
        let mut h = staff(view);
        let who = h.query_by_label("콩 · 회의 중").is_some();
        let who = if who {
            "콩 · 회의 중"
        } else {
            "메밀 · 일하는 중"
        };
        click(&mut h, who);
        h.get_by_label_contains("해고할 수 없어요");
        click(&mut h, "해고");
        assert!(h.query_by_label("해고하기").is_none(), "{who}");
    }
}

#[test]
fn job_text_can_be_edited() {
    let mut h = open(&["콩 · 대기"]);
    h.get_by_label("직무 · 조사원");
    click(&mut h, "고치기");
    write(
        &mut h,
        Role::MultilineTextInput,
        "지시 글",
        "출처를 적는다.",
    );
    click(&mut h, "직무 저장");
    let job = Job {
        name: "조사원".into(),
        text: "출처를 적는다.".into(),
    };
    assert_eq!(orders(&h), [Order::SaveJob(job)]);
}

#[test]
fn new_job_is_chosen_for_the_employee_being_hired() {
    let mut h = open(&["새 직무"]);
    // 이미 있는 이름으로는 만들 수 없음
    write(&mut h, Role::TextInput, "직무 이름", "개발자");
    click(&mut h, "더하기");
    assert!(h.state().done.is_empty());
    write(&mut h, Role::TextInput, "직무 이름", "디자이너");
    write(
        &mut h,
        Role::MultilineTextInput,
        "지시 글",
        "색부터 정한다.",
    );
    click(&mut h, "더하기");
    let job = Job {
        name: "디자이너".into(),
        text: "색부터 정한다.".into(),
    };
    assert_eq!(orders(&h), [Order::SaveJob(job.clone())]);
    change(&mut h, |v| v.jobs.push(job));
    h.get_by_label("직무 · 디자이너");
}

#[test]
fn only_a_job_nobody_has_can_be_dropped() {
    let mut h = open(&["콩 · 대기", "직무 지우기"]);
    assert!(h.state().done.is_empty());
    change(&mut h, |v| {
        v.jobs.push(Job {
            name: "디자이너".into(),
            text: String::new(),
        });
    });
    for name in ["새 직원 채용", "디자이너", "직무 지우기"] {
        click(&mut h, name);
    }
    assert_eq!(orders(&h), [Order::DropJob("디자이너".into())]);
    // 지운 직무로 채용해 되살리지 않음
    h.get_by_label("직무 · 개발자");
}

#[test]
fn meeting_room_opens_from_the_staff_room() {
    let mut h = open(&[]);
    click(&mut h, "회의실");
    h.get_by_label("소집하기");
}

/// 고르거나 되물어도 명부와 직무 칸, 아래 줄은 그 자리에 있음.
#[test]
fn choosing_does_not_move_the_columns() {
    for size in [[1280.0, 800.0], [800.0, 600.0]] {
        let mut h = open(&[]);
        h.set_size(size.into());
        h.run_steps(4);
        // 좁은 창에서는 직무 칸이 가운데 칸 안에 있음
        let wide = size[0] > 1000.0;
        let still = [
            "콩 · 대기",
            "민트 · 다 했어요",
            "새 직원 채용",
            "새 직무",
            "직무 지우기",
        ];
        let still = &still[..if wide { 5 } else { 3 }];
        let spots = |h: &H| -> Vec<_> { still.iter().map(|n| h.get_by_label(n).rect()).collect() };
        let before = spots(&h);
        for who in [
            "콩 · 대기",
            "메밀 · 일하는 중",
            "콩 · 대기",
            "해고",
            "그만두기",
            "고치기",
            "새 직원 채용",
        ] {
            click(&mut h, who);
            assert_eq!(spots(&h), before, "{who} {size:?}");
        }
    }
}

#[test]
fn form_stays_when_a_tool_is_chosen() {
    for size in [[1280.0, 800.0], [800.0, 600.0]] {
        let mut h = open(&[]);
        h.set_size(size.into());
        h.run_steps(4);
        let spots = |h: &H| {
            ["부서", "첫 업무"].map(|n| h.get_all_by_label(n).map(|n| n.rect()).collect::<Vec<_>>())
        };
        let before = spots(&h);
        for name in ["Codex", "내 도구", "Claude Code", "기획자", "모습 바꾸기"] {
            click(&mut h, name);
            assert_eq!(spots(&h), before, "{name} {size:?}");
        }
        super::account_tests::open(&mut h, "모델");
        assert_eq!(spots(&h), before, "펼침 {size:?}");
        click(&mut h, "내 모델 · 집 서버");
        assert_eq!(spots(&h), before, "내 모델 {size:?}");
    }
}

/// 줄 안의 글 위를 눌러도 그 줄이 눌림.
#[test]
fn a_row_can_be_clicked_on_its_text() {
    let click_low = |h: &mut H, name: &str| {
        let r = h.get_by_role_and_label(Role::Button, name).rect();
        let at = eframe::egui::pos2(r.left() + 62.0, r.bottom() - 14.0);
        for pressed in [true, false] {
            h.event(Event::PointerMoved(at));
            h.event(Event::PointerButton {
                pos: at,
                button: eframe::egui::PointerButton::Primary,
                pressed,
                modifiers: eframe::egui::Modifiers::NONE,
            });
            h.run_steps(3);
        }
    };
    let mut h = open(&[]);
    click_low(&mut h, "콩 · 대기");
    h.get_by_label("직무 · 조사원");
    // 사무실의 목록도 같음
    let mut h = show(busy_company());
    h.state_mut().shell.chosen.clear();
    h.run_steps(3);
    click_low(&mut h, "콩 · 대기");
    h.get_by_role(Role::MultilineTextInput);
}

/// 알리는 글이 한 줄이든 두 줄이든 아래 버튼은 그 자리에 있음.
#[test]
fn long_notice_does_not_move_the_buttons() {
    let mut h = open(&["두부 · 퇴근"]);
    let spots = |h: &H| {
        ["해고", "출근", "채팅 열기"].map(|n| h.get_by_role_and_label(Role::Button, n).rect())
    };
    let before = spots(&h);
    change(&mut h, |v| {
        v.desks[6].failed = Some("이유가 길어요. ".repeat(20))
    });
    h.get_by_label_contains("출근하지 못했어요");
    assert_eq!(spots(&h), before);
}

#[test]
fn rows_of_the_roster_do_not_overlap() {
    let h = open(&[]);
    let row = |n| h.get_by_role_and_label(Role::Button, n).rect();
    assert!(row("메밀 · 일하는 중").bottom() <= row("콩 · 대기").top());
}

/// 지원서를 띄워 둔 사이에 명부가 바뀌면 권하는 것도 따라 바뀜.
#[test]
fn untouched_application_follows_the_roster() {
    let mut h = open(&[]);
    // 지원서는 여덟 번째 얼굴을 권하고 있었음
    change(&mut h, |v| v.desks[0].employee.look = Some(7));
    click(&mut h, "직원만 등록");
    let Order::Hire { profile, .. } = orders(&h).remove(0) else {
        panic!("채용이 아님");
    };
    assert_ne!(profile.look, 7);
}

/// 결재함에 온 직원의 얼굴은 명부의 차례가 아니라 그 직원의 모습임.
#[test]
fn face_in_the_inbox_is_the_look_of_the_employee() {
    use crate::inbox_view::{About, papers};
    let mut view = company().here.unwrap().1;
    for d in &mut view.desks {
        d.employee.look = Some(d.employee.look() + 3);
    }
    let all = papers(&view);
    assert!(!all.is_empty());
    for p in all {
        if let About::Staff(look, d, _) = p.about {
            assert_eq!(look, d.employee.look());
        }
    }
}
