//! 모델과 사고 수준 고르기, 사용 한도 보기.

use super::staff_tests::staff;
use super::tests::*;
use super::*;
use dot_core::{
    account::{Account, Limits, ToolModel, Window, now},
    employee::Profile,
    tools::{ToolId, ToolOrder},
};
use eframe::egui::{Key, accesskit::Role};
use egui_kittest::{Harness, Node, kittest::NodeT, kittest::Queryable};
use std::{collections::HashMap, sync::Arc};

type H = Harness<'static, S>;
type Accounts = HashMap<ToolId, Account>;

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn models(all: &[(&str, &str, &[&str])]) -> Vec<ToolModel> {
    let one = |(name, label, efforts): &(&str, &str, &[&str])| ToolModel {
        name: name.to_string(),
        label: label.to_string(),
        full: None,
        efforts: efforts.iter().map(|e| e.to_string()).collect(),
    };
    all.iter().map(one).collect()
}

/// 글의 숫자가 시험하는 동안 바뀌지 않게 1초만 지난 때로 둠.
fn windows() -> Vec<Window> {
    let after = |minutes: i64| Some(now() + minutes * 60 + 59);
    let one = |name: &str, used, resets| Window {
        name: name.into(),
        used,
        resets,
    };
    vec![
        one("5시간", 39, after(130)),
        one("일주일", 84, after(3 * 1440 + 125)),
        one("일주일 · Fable", 32, after(3 * 1440 + 125)),
    ]
}

fn asked() -> i64 {
    now() - 181
}

/// Claude Code는 한도를 알려 주고 Codex는 로그인하지 않음.
pub(super) fn accounts() -> Arc<Accounts> {
    let claude = models(&[
        ("opus", "Opus 5.5", &EFFORTS),
        ("claude-fable-5-2", "Fable 5.2", &EFFORTS),
        ("sonnet", "Sonnet 5.5", &EFFORTS),
        (
            "claude-opus-4-6",
            "Opus 4.6",
            &["low", "medium", "high", "max"],
        ),
        ("claude-haiku-4-5", "Haiku 4.5", &[]),
        ("claude-sonnet-5", "Sonnet 5", &EFFORTS),
        ("claude-opus-5", "Opus 5", &EFFORTS),
        ("claude-fable-5", "Fable 5", &EFFORTS),
    ]);
    let codex = models(&[
        ("gpt-6.3-astra", "GPT-6.3-Astra", &["low", "high", "ultra"]),
        ("gpt-6-sol", "GPT-6-Sol", &["low", "high"]),
    ]);
    let known = Account {
        models: claude,
        now: Some("opus".into()),
        limits: Limits::Known(windows()),
        asked: asked(),
        seen: Some((windows(), asked())),
        by_login: false,
    };
    let out = Account {
        models: codex,
        now: Some("gpt-6-sol".into()),
        limits: Limits::LoggedOut,
        asked: asked(),
        seen: None,
        by_login: false,
    };
    Arc::new([(ToolId::Claude, known), (ToolId::Codex, out)].into())
}

fn company() -> BuildingView {
    with_tools(busy_company())
}

fn click(h: &mut H, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(4);
}

/// 고르는 칸을 열어 하나를 고름.
pub(super) fn choose(h: &mut H, what: &str, word: &str) {
    open(h, what);
    click(h, word);
}

pub(super) fn open(h: &mut H, what: &str) {
    field(h, what).click();
    h.run_steps(4);
}

/// 고르는 칸. 이름은 "모델: 고른 것"처럼 바뀜.
pub(super) fn field<'a>(h: &'a H, what: &str) -> Node<'a> {
    let start = format!("{what}: ");
    let all = h.get_all_by_role(Role::Button);
    let is_it = |n: &Node<'a>| {
        n.accesskit_node()
            .label()
            .unwrap_or_default()
            .starts_with(&start)
    };
    let mut found: Vec<_> = all.filter(is_it).collect();
    assert_eq!(found.len(), 1, "{what}");
    found.remove(0)
}

fn shown(h: &H, what: &str) -> String {
    let name = field(h, what).accesskit_node().label().unwrap();
    name.split_once(": ").unwrap().1.into()
}

fn tool_room(change: impl FnOnce(&mut Accounts)) -> H {
    let mut v = company();
    let accounts = Arc::make_mut(&mut v.tools.accounts);
    change(accounts);
    let mut h = show(v);
    h.set_size([1280.0, 800.0].into());
    h.get_by_label("도구실").click();
    h.run_steps(3);
    h
}

fn claude(change: impl FnOnce(&mut Account)) -> H {
    tool_room(|all| change(all.get_mut(&ToolId::Claude).unwrap()))
}

/// 새로 물어보았으나 답을 듣지 못함.
fn failed(a: &mut Account) {
    a.limits = Limits::Unknown("도구가 답하지 않았어요".into());
    a.seen.as_mut().unwrap().1 = now() - 2 * 3600 - 1;
}

/// 흔들리지 않는지 보고 그림으로 남길 모습들.
pub(super) fn account_screens() -> Vec<(&'static str, H)> {
    let picking = |what: &str| {
        let mut h = staff(company());
        open(&mut h, what);
        h
    };
    let mut hire = show(company());
    hire.run_steps(2);
    hire.get_by_label("새 직원 채용").click();
    hire.run_steps(3);
    open(&mut hire, "모델");
    vec![
        ("pick-model", picking("모델")),
        ("pick-effort", picking("사고 수준")),
        ("pick-hire", hire),
        ("limits-old", claude(failed)),
        (
            "limits-key",
            claude(|a| (a.limits, a.seen) = (Limits::NoPlan, None)),
        ),
        ("limits-login", claude(|a| a.by_login = true)),
        (
            "limits-many",
            claude(|a| a.seen.as_mut().unwrap().0.extend_from_within(..)),
        ),
        ("limits-asking", tool_room(|all| all.clear())),
    ]
}

fn hired(h: &H) -> Profile {
    let all = h.state().done.iter().find_map(|o| match o {
        BuildingOrder::On(_, Order::Hire { profile, .. }) => Some(profile.clone()),
        _ => None,
    });
    all.unwrap()
}

#[test]
fn model_and_effort_are_chosen_when_hiring() {
    let mut h = staff(company());
    assert_eq!(shown(&h, "모델"), "도구 설정대로");
    assert_eq!(shown(&h, "사고 수준"), "도구 설정대로");
    choose(&mut h, "모델", "Fable 5.2");
    choose(&mut h, "사고 수준", "아주 높음 · xhigh");
    assert_eq!(shown(&h, "모델"), "Fable 5.2");
    click(&mut h, "직원만 등록");
    let p = hired(&h);
    assert_eq!(p.engine.as_deref(), Some("claude-fable-5-2"));
    assert_eq!(p.effort.as_deref(), Some("xhigh"));
    assert_eq!(p.model, None);
}

#[test]
fn only_efforts_the_model_takes_are_shown() {
    let mut h = staff(company());
    choose(&mut h, "사고 수준", "아주 높음 · xhigh");
    // 이 모델은 xhigh를 받지 않음
    choose(&mut h, "모델", "Opus 4.6");
    assert_eq!(shown(&h, "사고 수준"), "도구 설정대로");
    open(&mut h, "사고 수준");
    assert!(h.query_by_label("아주 높음 · xhigh").is_none());
    click(&mut h, "최대 · max");
    choose(&mut h, "모델", "Haiku 4.5");
    assert_eq!(shown(&h, "사고 수준"), "도구 설정대로");
    h.get_by_label_contains("사고 수준을 고를 수 없");
    open(&mut h, "사고 수준");
    assert!(h.query_by_label("낮음 · low").is_none());
}

/// 도구실에서 정한 모델이 있으면 그 모델이 받는 것만 보임.
#[test]
fn efforts_follow_the_model_of_the_tool_room() {
    let mut v = company();
    let mut tools = (*v.tools.tools).clone();
    tools.claude.model = Some("claude-opus-4-6".into());
    v.tools.tools = tools.into();
    let mut h = staff(v);
    open(&mut h, "사고 수준");
    h.get_by_label("최대 · max");
    assert!(h.query_by_label("아주 높음 · xhigh").is_none());
}

#[test]
fn another_tool_does_not_keep_the_model_and_effort() {
    let mut h = staff(company());
    choose(&mut h, "모델", "Opus 5.5");
    choose(&mut h, "사고 수준", "높음 · high");
    click(&mut h, "Codex");
    assert_eq!(shown(&h, "모델"), "도구 설정대로");
    assert_eq!(shown(&h, "사고 수준"), "도구 설정대로");
    open(&mut h, "모델");
    h.get_by_label("GPT-6-Sol");
    assert!(h.query_by_label("Opus 5.5").is_none());
}

#[test]
fn my_own_model_takes_no_effort() {
    let mut h = staff(company());
    choose(&mut h, "모델", "Opus 5.5");
    choose(&mut h, "사고 수준", "높음 · high");
    choose(&mut h, "모델", "내 모델 · 집 서버");
    click(&mut h, "직원만 등록");
    let p = hired(&h);
    assert!(p.model.is_some());
    assert_eq!((p.engine, p.effort), (None, None));
}

#[test]
fn working_employee_is_told_when_the_change_applies() {
    let mut v = company();
    // 고르려는 모델이 목록에서 사라졌어도 고른 것은 보임
    let desk = &mut v.here.as_mut().unwrap().1.desks[2];
    desk.employee.engine = Some("claude-gone".into());
    let mut h = staff(v);
    click(&mut h, "메밀 · 일하는 중");
    assert_eq!(shown(&h, "모델"), "claude-gone");
    choose(&mut h, "모델", "Sonnet 5.5");
    choose(&mut h, "사고 수준", "낮음 · low");
    h.get_by_label_contains("다음 출근부터 적용돼요. 하던 대화는 이어 가요");
    click(&mut h, "저장");
    let Some(BuildingOrder::On(_, Order::Edit { profile, .. })) = h.state().done.last().cloned()
    else {
        panic!()
    };
    assert_eq!(profile.engine.as_deref(), Some("sonnet"));
    assert_eq!(profile.effort.as_deref(), Some("low"));
    let desks = &mut h.state_mut().view.here.as_mut().unwrap().1.desks;
    desks[2].employee.set(profile);
    h.run_steps(4);
    h.get_by_label_contains("지금은 전에 고른 것으로 일하고 있어요");
}

#[test]
fn escape_closes_only_the_list() {
    let mut h = show(company());
    h.get_by_label("새 직원 채용").click();
    h.run_steps(3);
    open(&mut h, "모델");
    h.get_by_label("Opus 5.5");
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(h.query_by_label("Opus 5.5").is_none());
    h.get_by_label("채용하고 출근");
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(h.query_by_label("채용하고 출근").is_none());
}

// ---------------------------------------------------------------- 한도

#[test]
fn limits_are_shown_with_their_time() {
    let h = claude(|_| {});
    h.get_by_label("5시간 39% 썼어요 · 2시간 10분 뒤에 다시 차요");
    h.get_by_label("일주일 84% 썼어요 · 3일 2시간 뒤에 다시 차요");
    h.get_by_label("3분 전에 확인했어요");
    // 도구를 하나씩 열지 않아도 가장 많이 쓴 한도가 보임
    h.get_by_label("직원 2명 · 한도 84% 씀");
}

#[test]
fn unknown_limits_are_not_shown_as_zero() {
    let says = |h: &H, text: &str| {
        h.get_by_label_contains(text);
        assert!(h.query_by_label_contains("% 썼어요").is_none(), "{text}");
        assert!(h.query_by_label_contains("% 씀").is_none(), "{text}");
    };
    says(
        &claude(|a| (a.limits, a.seen) = (Limits::NoPlan, None)),
        "요금제 한도가 없어요",
    );
    says(
        &claude(|a| (a.limits, a.seen) = (Limits::LoggedOut, None)),
        "로그인하면 한도가 보여요",
    );
    let unknown = Limits::Unknown("도구가 답하지 않았어요".into());
    says(
        &claude(|a| (a.limits, a.seen) = (unknown, None)),
        "도구가 답하지 않았어요",
    );
    says(&tool_room(|all| all.clear()), "한도를 물어보는 중이에요");
}

#[test]
fn old_limits_say_so() {
    let h = claude(failed);
    h.get_by_label("5시간 39% 썼어요 · 2시간 10분 뒤에 다시 차요");
    h.get_by_label("2시간 전 값이에요. 새로 확인하지 못했어요");
    assert!(h.query_by_label_contains("% 씀").is_none());
}

/// 직원이 쓰는 계정의 것이 아닐 수 있음.
#[test]
fn limits_of_another_login_say_so() {
    let h = claude(|a| a.by_login = true);
    h.get_by_label("5시간 39% 썼어요 · 2시간 10분 뒤에 다시 차요");
    h.get_by_label_contains("이 컴퓨터에 로그인한 계정의 한도예요");
    assert!(h.query_by_label_contains("% 씀").is_none());
}

/// 다시 찬 뒤의 값은 모름.
#[test]
fn window_that_has_passed_does_not_show_its_old_percent() {
    let h = claude(|a| {
        let (all, _) = a.seen.as_mut().unwrap();
        all[0].resets = Some(now() - 5);
    });
    h.get_by_label("5시간 다시 찰 때가 지났어요. 다시 확인해 주세요");
    assert!(h.query_by_label_contains("39%").is_none());
}

#[test]
fn old_limits_are_asked_again_when_the_tool_room_is_open() {
    let fresh = claude(|_| {});
    assert_eq!(fresh.state().done, []);
    let h = claude(|a| a.asked = now() - 601);
    let asks = |o: &BuildingOrder| *o == BuildingOrder::Tool(ToolOrder::Limits);
    assert!(!h.state().done.is_empty() && h.state().done.iter().all(asks));
}

#[test]
fn passed_window_is_asked_again_soon_unless_asking_just_failed() {
    let past = |a: &mut Account| {
        let all = &mut a.seen.as_mut().unwrap().0;
        all[0].resets = Some(now() - 5);
        if let Limits::Known(known) = &mut a.limits {
            *known = all.clone();
        }
    };
    assert_ne!(claude(past).state().done, []);
    let h = claude(|a| {
        failed(a);
        past(a);
    });
    assert_eq!(h.state().done, []);
}

/// 답이 오기 전과 뒤에, 다른 도구를 골라도 아래 칸의 자리가 같음.
#[test]
fn limits_do_not_push_what_is_below() {
    let place = |h: &H| h.get_by_label("직원에게 쓸 설정").rect();
    let want = place(&claude(|_| {}));
    assert_eq!(place(&tool_room(|all| all.clear())), want);
    assert_eq!(place(&claude(failed)), want);
    // 모델마다 한도가 따로 있으면 줄이 더 많음
    let many = claude(|a| {
        let all = &mut a.seen.as_mut().unwrap().0;
        all.extend_from_within(..);
    });
    assert_eq!(place(&many), want);
    let mut key = claude(|a| (a.limits, a.seen) = (Limits::NoPlan, None));
    assert_eq!(place(&key), want);
    key.state_mut().view.tools.reading = [ToolId::Claude].into();
    key.run_steps(3);
    assert_eq!(place(&key), want);
}
