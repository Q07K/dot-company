use super::*;
use crate::claude::Change;
use uuid::Uuid;

fn prompt(text: &str) -> Entry {
    Entry::Hook(Hook::Prompt { text: text.into() })
}
fn said(id: &str, index: u32, done: bool, delta: &str) -> Entry {
    Entry::Hook(Hook::Said {
        message_id: id.into(),
        index,
        done,
        delta: delta.into(),
    })
}
fn tool(id: &str, name: &str) -> Entry {
    Entry::Hook(Hook::ToolStarted {
        id: id.into(),
        tool: name.into(),
        target: "a.py".into(),
    })
}
fn tool_done(id: &str) -> Entry {
    Entry::Hook(Hook::ToolFinished { id: id.into() })
}
fn stopped(last: Option<&str>) -> Entry {
    Entry::Hook(Hook::Stopped {
        last: last.map(Into::into),
    })
}
fn asked(id: AskId) -> Entry {
    Entry::Asked {
        id,
        ask: Ask {
            tool: "Bash".into(),
            change: Change::Command {
                command: "ls".into(),
                why: None,
            },
        },
    }
}
fn chat(entries: &[Entry]) -> Chat {
    let mut c = Chat::default();
    entries.iter().for_each(|e| c.apply(e));
    c
}
fn step(tool: &str, done: bool) -> Step {
    Step {
        tool: tool.into(),
        target: "a.py".into(),
        done,
        denied: false,
    }
}
fn talk(text: &str, done: bool) -> Item {
    Item::Said {
        text: text.into(),
        done,
    }
}
fn me(text: &str) -> Item {
    Item::Me { text: text.into() }
}

#[test]
fn streams_one_message() {
    let mut c = chat(&[prompt("안녕"), said("m1", 0, false, "안녕\n")]);
    assert_eq!(c.items, [me("안녕"), talk("안녕\n", false)]);
    c.apply(&said("m1", 1, true, "하세요"));
    assert_eq!(c.items, [me("안녕"), talk("안녕\n하세요", true)]);
}

#[test]
fn groups_tool_steps() {
    let c = chat(&[
        tool("1", "Read"),
        tool_done("1"),
        tool("2", "Glob"),
        said("m1", 0, true, "고칠게요"),
        tool("3", "Edit"),
    ]);
    let want = [
        Item::Did {
            steps: vec![step("Read", true), step("Glob", false)],
        },
        talk("고칠게요", true),
        Item::Did {
            steps: vec![step("Edit", false)],
        },
    ];
    assert_eq!(c.items, want);
}

#[test]
fn command_is_not_doubled() {
    let command = Entry::Command {
        text: "/review".into(),
    };
    let c = chat(&[command, prompt("/review")]);
    assert_eq!(
        c.items,
        [Item::Command {
            text: "/review".into()
        }]
    );
}

#[test]
fn same_words_twice_are_kept() {
    assert_eq!(
        chat(&[prompt("계속"), prompt("계속")]).items,
        [me("계속"), me("계속")]
    );
}

#[test]
fn answered_elsewhere() {
    let id = AskId(Uuid::new_v4());
    let mut c = chat(&[asked(id)]);
    assert_eq!(c.open_ask(), Some(id));
    c.apply(&Entry::Answered {
        id,
        answer: Answered::Elsewhere,
    });
    assert_eq!(c.open_ask(), None);
    assert!(matches!(
        &c.items[..],
        [Item::Asked {
            answer: Some(Answered::Elsewhere),
            ..
        }]
    ));
}

#[test]
fn stop_fills_missing_message() {
    let c = chat(&[
        prompt("해 줘"),
        said("m1", 0, true, "네"),
        stopped(Some("네")),
        prompt("또"),
        tool("1", "Read"),
        stopped(Some("끝")),
    ]);
    let want = [
        me("해 줘"),
        talk("네", true),
        me("또"),
        Item::Did {
            steps: vec![step("Read", true)],
        },
        talk("끝", true),
    ];
    assert_eq!(c.items, want);
}

#[test]
fn next_prompt_closes_interrupted_turn() {
    // 도중에 멈추면 Stop이 오지 않음
    let c = chat(&[
        said("m1", 0, false, "하는 중\n"),
        tool("1", "Read"),
        prompt("그만"),
    ]);
    let want = [
        talk("하는 중\n", true),
        Item::Did {
            steps: vec![step("Read", true)],
        },
        me("그만"),
    ];
    assert_eq!(c.items, want);
}

#[test]
fn replay_gives_same_chat() {
    let id = AskId(Uuid::new_v4());
    let entries = [
        prompt("고쳐 줘"),
        said("m1", 0, false, "네\n"),
        said("m1", 1, true, ""),
        tool("1", "Edit"),
        asked(id),
        Entry::Answered {
            id,
            answer: Answered::Denied {
                message: Some("테스트부터".into()),
            },
        },
        Entry::Notice {
            text: "알림".into(),
        },
        stopped(None),
    ];
    let again: Vec<Entry> = entries
        .iter()
        .map(|e| serde_json::from_str(&serde_json::to_string(e).unwrap()).unwrap())
        .collect();
    assert_eq!(chat(&again).items, chat(&entries).items);
    assert_eq!(chat(&entries).items.len(), 5);
}

#[test]
fn denied_step_is_over() {
    let id = AskId(uuid::Uuid::new_v4());
    let answer = Answered::Denied { message: None };
    let mut c = chat(&[prompt("고쳐 줘"), tool("1", "Read"), tool("2", "Bash")]);
    c.apply(&asked(id));
    c.apply(&Entry::Answered { id, answer });
    let Item::Did { steps } = &c.items[1] else {
        panic!()
    };
    let seen: Vec<_> = steps.iter().map(|s| (s.done, s.denied)).collect();
    assert_eq!(seen, [(false, false), (true, true)]);
}
