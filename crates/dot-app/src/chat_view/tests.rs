use super::*;
use dot_core::{
    chat::{Chat, Entry},
    claude::{Ask, Change, Hook},
    company::{Unsent, Why},
    employee::{Employee, EmployeeId},
    wire::{Frame, Kind, read_frame},
};
use eframe::egui::{Event, ImeEvent, Key, Modifiers, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::Arc;

pub(crate) fn desk(entries: &[Entry]) -> Desk {
    let mut chat = Chat::default();
    entries.iter().for_each(|e| chat.apply(e));
    let id = EmployeeId::new("ssuk").unwrap();
    Desk {
        employee: Employee::new(id, "쑥".into(), "개발자".into()),
        presence: Presence::Idle,
        chat: Arc::new(chat),
        pending: vec![],
        screen: ScreenWish::Closed,
        unsent: vec![],
        needs_restart: false,
        failed: None,
        since: None,
    }
}

pub(crate) fn edit_request(id: AskId) -> Entry {
    Entry::Asked {
        id,
        ask: Ask {
            tool: "Edit".into(),
            change: Change::Edit {
                file: r"C:\work\calc.py".into(),
                old: "def add(a, b):\n    return a - b".into(),
                new: "def add(a, b):\n    return a + b".into(),
                everywhere: false,
            },
        },
    }
}

struct S {
    desk: Desk,
    talk: Talk,
    done: Vec<ChatAction>,
    screen: Option<ToolScreen>,
}

type H = Harness<'static, S>;

fn show(desk: Desk) -> H {
    let state = S {
        desk,
        talk: Talk::default(),
        done: vec![],
        screen: None,
    };
    let mut h = Harness::builder()
        .with_size([700.0, 600.0])
        .with_step_dt(0.02)
        .with_context_setup(crate::theme::set)
        .build_ui_state(
            |ui, s: &mut S| {
                let a = chat(ui, &s.desk, 0, false, &mut s.talk, s.screen.as_mut());
                if a != ChatAction::None {
                    s.done.push(a);
                }
            },
            state,
        );
    h.run_steps(2);
    h
}

fn type_in(h: &mut H, text: &str) {
    h.get_by_role(Role::MultilineTextInput).focus();
    h.run_steps(2);
    h.event(Event::Text(text.into()));
    h.run_steps(1);
}

fn preedit(text: &str) -> Event {
    Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: None,
    })
}

#[test]
fn enter_sends_and_shift_enter_does_not() {
    let mut h = show(desk(&[]));
    type_in(&mut h, "하나");
    h.key_press_modifiers(Modifiers::SHIFT, Key::Enter);
    h.run_steps(1);
    h.event(Event::Text("둘".into()));
    h.run_steps(1);
    assert!(h.state().done.is_empty());
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().done, [ChatAction::Say("하나\n둘".into())]);
    assert_eq!(h.state().talk.draft, "");
    // 빈 칸에서는 보내지 않음
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().done.len(), 1);
    assert_eq!(h.state().talk.draft, "");
}

#[test]
fn enter_while_composing_does_not_send() {
    let mut h = show(desk(&[]));
    type_in(&mut h, "안녕");
    h.event(preedit("가"));
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(1);
    assert!(h.state().done.is_empty());
    // 글자가 확정되며 같이 온 엔터는 마지막 글자까지 보냄
    h.event(Event::Ime(ImeEvent::Commit("가".into())));
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().done, [ChatAction::Say("안녕가".into())]);
}

#[test]
fn allow_needs_a_click() {
    let id = AskId(uuid::Uuid::new_v4());
    let mut h = show(desk(&[edit_request(id)]));
    h.run_steps(30);
    for _ in 0..12 {
        for k in [Key::Enter, Key::Space, Key::Y, Key::Tab] {
            h.key_press(k);
            h.run_steps(1);
        }
    }
    let answered = |h: &H| {
        let done = h.state().done.iter();
        done.filter(|a| matches!(a, ChatAction::Answer(..))).count()
    };
    assert_eq!(answered(&h), 0);
    h.get_by_label("허용").click();
    h.run_steps(2);
    assert_eq!(answered(&h), 1);
    assert_eq!(
        h.state().done.last(),
        Some(&ChatAction::Answer(id, Answer::Allow))
    );
}

#[test]
fn fresh_card_ignores_clicks() {
    let mut h = show(desk(&[]));
    let id = AskId(uuid::Uuid::new_v4());
    h.state_mut().desk = desk(&[edit_request(id)]);
    h.run_steps(3);
    h.get_by_label("허용").click();
    h.run_steps(1);
    assert!(h.state().done.is_empty());
    h.run_steps(30);
    h.get_by_label("허용").click();
    h.run_steps(1);
    assert_eq!(h.state().done, [ChatAction::Answer(id, Answer::Allow)]);
}

#[test]
fn next_card_ignores_a_double_click() {
    let [a, b] = [(), ()].map(|()| AskId(uuid::Uuid::new_v4()));
    let mut h = show(desk(&[edit_request(a), edit_request(b)]));
    h.run_steps(30);
    h.get_all_by_label("허용").next().unwrap().click();
    h.run_steps(1);
    assert_eq!(h.state().done, [ChatAction::Answer(a, Answer::Allow)]);
    h.state_mut().desk = desk(&[edit_request(b)]);
    h.run_steps(1);
    h.get_by_label("허용").click();
    h.run_steps(1);
    assert_eq!(h.state().done.len(), 1);
}

#[test]
fn deny_sends_reason() {
    let id = AskId(uuid::Uuid::new_v4());
    let mut h = show(desk(&[edit_request(id)]));
    h.run_steps(30);
    h.get_by_role(Role::TextInput).focus();
    h.run_steps(2);
    h.event(Event::Text("테스트부터".into()));
    h.run_steps(1);
    h.get_by_label("거절").click();
    h.run_steps(2);
    let message = Some("테스트부터".into());
    assert_eq!(
        h.state().done,
        [ChatAction::Answer(id, Answer::Deny { message })]
    );
}

#[test]
fn answered_card_has_no_buttons() {
    let id = AskId(uuid::Uuid::new_v4());
    let answer = Answered::Elsewhere;
    let h = show(desk(&[edit_request(id), Entry::Answered { id, answer }]));
    h.get_by_label("도구 화면에서 답했어요");
    assert!(h.query_by_label("허용").is_none());
    assert!(h.query_by_label("거절").is_none());
    assert!(h.query_by_label("결재 요청").is_none());
}

#[test]
fn unsent_text_returns_to_draft() {
    let mut h = show(desk(&[]));
    type_in(&mut h, "새 글");
    let unsent = |number, text: &str| Unsent {
        number,
        text: text.into(),
        why: "결재를 기다리는 중이에요".into(),
    };
    h.state_mut().desk.unsent = vec![unsent(1, "하나"), unsent(2, "둘")];
    h.run_steps(3);
    assert_eq!(h.state().talk.draft, "하나\n둘\n새 글");
    h.get_by_label("결재를 기다리는 중이에요");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().talk.draft, "");
    assert!(h.query_by_label("결재를 기다리는 중이에요").is_none());
}

#[test]
fn absent_employee_can_be_clocked_in() {
    let mut d = desk(&[]);
    d.presence = Presence::Trouble;
    d.failed = Some("No conversation found".into());
    let mut h = show(d);
    h.get_by_label("No conversation found");
    h.get_by_label("새 대화로 출근").click();
    h.run_steps(2);
    h.get_by_label("다시 출근").click();
    h.run_steps(2);
    assert_eq!(
        h.state().done,
        [ChatAction::StartFresh, ChatAction::ClockIn]
    );
}

#[test]
fn talk_is_shown() {
    let prompt = Entry::Hook(Hook::Prompt {
        text: "고쳐 줘".into(),
    });
    let mut d = desk(&[prompt]);
    d.pending = vec!["하나 더".into()];
    d.screen = ScreenWish::Open { why: Why::Command };
    let h = show(d);
    h.get_by_label("고쳐 줘");
    h.get_by_label("하나 더");
    h.get_by_label("닫기");
}

#[test]
fn input_box_grows_with_the_text() {
    let mut h = show(desk(&[]));
    h.run_steps(5);
    // 보이는 칸은 입력 칸의 다음 줄과 겹치지 않는 높이임
    let room = |h: &H| {
        let send = h
            .get_by_label("Enter 보내기 · Shift+Enter 줄바꿈")
            .rect()
            .top();
        send - h.get_by_role(Role::MultilineTextInput).rect().top()
    };
    let one = room(&h);
    assert!((38.0..60.0).contains(&one), "{one}");
    type_in(&mut h, "하나\n둘\n셋\n넷");
    h.run_steps(5);
    let four = room(&h);
    assert!(four > one + 45.0, "{one} {four}");
}

#[test]
fn change_is_readable_before_allowing() {
    let content: Vec<_> = (1..=12).map(|n| format!("줄 {n}")).collect();
    let ask = Entry::Asked {
        id: AskId(uuid::Uuid::new_v4()),
        ask: Ask {
            tool: "Write".into(),
            change: Change::Write {
                file: "a.txt".into(),
                content: content.join("\n"),
            },
        },
    };
    // 앞에 대화가 길어 남은 자리가 없어도 칸이 줄지 않음
    let talk = (0..30).map(|n| Entry::Notice {
        text: n.to_string(),
    });
    let mut h = show(desk(&talk.chain([ask]).collect::<Vec<_>>()));
    h.run_steps(10);
    let top = h.get_by_label("a.txt").rect().bottom();
    let tall = h.get_by_label("허용").rect().top() - top;
    assert!(tall > 12.0 * 15.0, "{tall}");
}

#[test]
fn stopped_work_is_not_shown_as_going_on() {
    let started = Entry::Hook(Hook::ToolStarted {
        id: "1".into(),
        tool: "Write".into(),
        target: "a.txt".into(),
    });
    let mut d = desk(&[started]);
    d.presence = Presence::Working { doing: None };
    let mut h = show(d);
    h.get_by_label("하는 중: 쓰기 a.txt");
    // 앱이 꺼진 사이에 끝났거나 중간에 멈춤
    h.state_mut().desk.presence = Presence::Idle;
    h.run_steps(2);
    assert!(h.query_by_label("하는 중: 쓰기 a.txt").is_none());
    h.get_by_label("쓰기 1번");
}

/// 가짜 core에 붙은 도구 화면. 받은 키를 볼 수 있음.
struct FakeTerminal {
    rt: tokio::runtime::Runtime,
    io: tokio::io::DuplexStream,
}

impl FakeTerminal {
    fn new() -> (Self, ToolScreen) {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (io, screen) = rt.block_on(async {
            let (ours, mut io) = tokio::io::duplex(64 * 1024);
            let ours = tokio::spawn(async {
                let herdr = dot_core::herdr::Herdr::connect(ours).await.unwrap();
                herdr.attach("dot-ssuk", 80, 24).await.unwrap()
            });
            let mut hello = String::new();
            BufReader::with_capacity(1, &mut io)
                .read_line(&mut hello)
                .await
                .unwrap();
            let reply = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"version\":\"0.1.23\"}}\n";
            io.write_all(reply).await.unwrap();
            let q = read_frame(&mut io).await.unwrap();
            let q: serde_json::Value = serde_json::from_slice(&q.body).unwrap();
            let v = serde_json::json!({"jsonrpc": "2.0", "id": q["id"], "result": {"channel": 5}});
            let body = v.to_string().into_bytes();
            let f = Frame {
                channel: 0,
                kind: Kind::Data,
                body,
            };
            io.write_all(&f.encode()).await.unwrap();
            (io, ours.await.unwrap())
        });
        (Self { rt, io }, ToolScreen::new(screen, 80, 24))
    }

    fn keys(&mut self) -> Vec<u8> {
        let wait = std::time::Duration::from_millis(100);
        let io = &mut self.io;
        self.rt.block_on(async {
            let mut got = vec![];
            while let Ok(Ok(f)) = tokio::time::timeout(wait, read_frame(io)).await {
                if f.kind == Kind::Data {
                    got.extend(f.body);
                }
            }
            got
        })
    }
}

#[test]
fn screen_that_opens_by_itself_does_not_take_the_keyboard() {
    for why in [Why::FirstStart, Why::NoButtons, Why::Command] {
        let mut h = show(desk(&[]));
        type_in(&mut h, "테스트 고쳐");
        // 쓰는 중에 도구가 묻는 화면이 열림
        let (mut terminal, screen) = FakeTerminal::new();
        h.state_mut().desk.screen = ScreenWish::Open { why };
        h.state_mut().screen = Some(screen);
        h.run_steps(3);
        h.event(Event::Text(" 줘".into()));
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert_eq!(terminal.keys(), b"", "{why:?}");
        let said = ChatAction::Say("테스트 고쳐 줘".into());
        assert_eq!(h.state().done, [said], "{why:?}");
    }
}

#[test]
fn screen_opened_by_person_takes_the_keyboard() {
    let mut h = show(desk(&[]));
    let (mut terminal, screen) = FakeTerminal::new();
    h.state_mut().desk.screen = ScreenWish::Open { why: Why::Asked };
    h.state_mut().screen = Some(screen);
    h.run_steps(3);
    h.event(Event::Text("a".into()));
    h.run_steps(2);
    assert_eq!(terminal.keys(), b"a");
}

#[test]
fn enter_works_after_leaving_a_half_made_letter() {
    let mut h = show(desk(&[]));
    type_in(&mut h, "안녕");
    h.event(preedit("해"));
    h.run_steps(1);
    h.get_by_label("보내기").click();
    h.run_steps(3);
    h.state_mut().done.clear();
    type_in(&mut h, "ok");
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().done, [ChatAction::Say("ok".into())]);
}

#[test]
fn working_employee_is_not_sent_home_by_one_click() {
    let mut d = desk(&[]);
    d.presence = Presence::Working { doing: None };
    let mut h = show(d);
    h.get_by_label("퇴근").click();
    h.run_steps(3);
    assert!(h.state().done.is_empty());
    h.get_by_label("계속 일하기").click();
    h.run_steps(3);
    assert!(h.query_by_label("퇴근시키기").is_none());
    h.get_by_label("퇴근").click();
    h.run_steps(3);
    h.get_by_label("퇴근시키기").click();
    h.run_steps(3);
    assert_eq!(h.state().done, [ChatAction::ClockOut]);
}

#[test]
fn denied_step_is_not_counted_as_done() {
    let id = AskId(uuid::Uuid::new_v4());
    let answer = Answered::Denied { message: None };
    let started = Entry::Hook(Hook::ToolStarted {
        id: "1".into(),
        tool: "Edit".into(),
        target: "calc.py".into(),
    });
    let mut d = desk(&[started, edit_request(id), Entry::Answered { id, answer }]);
    d.presence = Presence::Working { doing: None };
    let h = show(d);
    h.get_by_label("거절함 1번");
}

/// 긴 글을 쓰겠다는 결재 요청.
fn long_request(id: AskId, lines: usize) -> Entry {
    let content: Vec<_> = (0..lines).map(|n| format!("줄 {n}")).collect();
    Entry::Asked {
        id,
        ask: Ask {
            tool: "Write".into(),
            change: Change::Write {
                file: "a.txt".into(),
                content: content.join("\n"),
            },
        },
    }
}

#[test]
fn only_visible_lines_of_a_long_change_are_drawn() {
    let id = AskId(uuid::Uuid::new_v4());
    let mut h = show(desk(&[long_request(id, 3000)]));
    h.run_steps(5);
    let drawn = h.query_all_by_label_contains("+ 줄").count();
    assert!((10..60).contains(&drawn), "{drawn}");
}

#[test]
fn answered_change_is_folded() {
    let id = AskId(uuid::Uuid::new_v4());
    let answer = Answered::Allowed;
    let mut h = show(desk(&[long_request(id, 5), Entry::Answered { id, answer }]));
    assert_eq!(h.query_all_by_label_contains("+ 줄").count(), 0);
    h.get_by_label("내용 보기").click();
    h.run_steps(5);
    assert_eq!(h.query_all_by_label_contains("+ 줄").count(), 5);
}
