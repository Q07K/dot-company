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
    Entry::Hook(Hook::ToolFinished {
        id: id.into(),
        worked: Some(true),
    })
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
        worked: done.then_some(true),
    }
}
/// 끝났다는 말을 듣지 못하고 지나간 일.
fn unheard(tool: &str) -> Step {
    Step {
        worked: None,
        ..step(tool, true)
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
            steps: vec![unheard("Read")],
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
            steps: vec![unheard("Read")],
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

// ---------------------------------------------------------------- 업무 보고서

const REPORT: &str =
    "# 고쳤어요\n## 한 일\n- 하나\n## 확인한 것\n- 확인함: 둘\n## 다음 할 일\n없음";

fn used(id: &str, name: &str, target: &str, failed: Option<bool>) -> Vec<Entry> {
    let id = id.to_string();
    let started = Hook::ToolStarted {
        id: id.clone(),
        tool: name.into(),
        target: target.into(),
    };
    let finished = failed.map(|failed| Hook::ToolFinished {
        id,
        worked: Some(!failed),
    });
    let both = [Some(started), finished].into_iter().flatten();
    both.map(Entry::Hook).collect()
}

fn reports(c: &Chat) -> Vec<(&str, bool)> {
    let all = c.items.iter().filter_map(|i| match i {
        Item::Report { report, taken, .. } => Some((report.title.as_str(), *taken)),
        _ => None,
    });
    all.collect()
}

#[test]
fn last_words_in_the_form_become_a_report() {
    // Claude Code는 말하는 대로 오고, Codex는 끝날 때 한꺼번에 옴
    let spoken = said("m1", 0, true, REPORT);
    for entries in [
        vec![prompt("고쳐 줘"), spoken, stopped(Some(REPORT))],
        vec![prompt("고쳐 줘"), stopped(Some(REPORT))],
    ] {
        let c = chat(&entries);
        assert_eq!(c.items.len(), 2);
        assert_eq!(reports(&c), [("고쳤어요", false)]);
        assert_eq!(c.report().unwrap().0.title, "고쳤어요");
    }
}

#[test]
fn only_the_last_words_are_a_report() {
    let c = chat(&[
        prompt("고쳐 줘"),
        said("m1", 0, true, REPORT),
        tool("1", "Read"),
        said("m2", 0, true, "다시 볼게요"),
        stopped(Some("다시 볼게요")),
    ]);
    assert_eq!(reports(&c), []);
}

#[test]
fn meeting_turn_is_never_a_report() {
    let c = chat(&[prompt("[dot-company 회의 1-1] 차례"), stopped(Some(REPORT))]);
    assert_eq!((reports(&c).len(), c.turns()), (0, 0));
}

#[test]
fn report_waits_until_it_is_taken_or_answered() {
    let mut c = chat(&[prompt("고쳐 줘"), stopped(Some(REPORT))]);
    // 회의에 다녀와도 아직 받지 않은 보고임
    for e in [
        prompt("[dot-company 회의 1-1] 차례"),
        said("m", 0, true, "동의해요"),
        stopped(Some("동의해요")),
    ] {
        c.apply(&e);
    }
    assert!(c.report().is_some());
    let mut talked = c.clone();
    talked.apply(&prompt("고마워"));
    assert!(talked.report().is_none());
    c.apply(&Entry::Taken);
    assert_eq!((c.report(), c.is_taken()), (None, true));
    assert_eq!(reports(&c), [("고쳤어요", true)]);
}

#[test]
fn taken_lasts_until_the_next_work() {
    let mut c = chat(&[prompt("안녕"), stopped(Some("네")), Entry::Taken]);
    c.apply(&Entry::Notice {
        text: "알림".into(),
    });
    assert!(c.is_taken());
    let mut next = c.clone();
    next.apply(&prompt("고쳐 줘"));
    assert!(!next.is_taken());
    c.apply(&stopped(Some("또")));
    assert!(!c.is_taken());
}

#[test]
fn every_end_has_its_own_number() {
    let mut c = chat(&[prompt("가"), stopped(Some("네"))]);
    let first = c.turns();
    c.apply(&prompt("나"));
    assert_eq!(c.turns(), first);
    c.apply(&stopped(Some(REPORT)));
    assert_eq!(c.turns(), first + 1);
}

#[test]
fn only_what_the_tool_said_it_did_is_seen() {
    let denied = AskId(Uuid::new_v4());
    let deny = Answered::Denied { message: None };
    let mut all = vec![prompt("옛일")];
    all.extend(used("0", "Edit", "old.rs", Some(false)));
    all.extend([stopped(Some("네")), prompt("고쳐 줘")]);
    all.extend(used("1", "Edit", "a.rs", Some(false)));
    all.extend(used("2", "Edit", "a.rs", Some(false)));
    all.extend(used("3", "Write", "b.rs", Some(true)));
    all.extend(used("4", "Read", "c.rs", Some(false)));
    all.extend(used("5", "Bash", "npm test", Some(true)));
    // 일하는 중에 한 말은 같은 일임
    all.push(prompt("문서도"));
    all.extend(used("6", "Bash", "npm test", Some(false)));
    all.extend(used("7", "Bash", "ls", None));
    all.push(asked(denied));
    all.push(Entry::Answered {
        id: denied,
        answer: deny,
    });
    // 도구 화면에서 거절하면 끝났다는 말이 오지 않음
    all.extend(used("8", "Edit", "d.rs", None));
    all.push(stopped(Some(REPORT)));
    let mut c = chat(&all);
    let want = Seen {
        files: vec!["a.rs".into()],
        commands: vec![
            Ran::new("npm test", End::Failed),
            Ran::new("npm test", End::Done),
            Ran::new("ls", End::Denied),
        ],
        away: false,
    };
    assert_eq!(c.report().unwrap().1, &want);
    // 보고서만 다시 쓴 것은 새 일이 아님
    c.apply(&Entry::Taken);
    let again = crate::report::Reply::Rewrite { missing: vec![] }.text();
    c.apply(&prompt(&again));
    c.apply(&stopped(Some(REPORT)));
    assert_eq!(c.report().unwrap().1, &want);
}

#[test]
fn unclear_end_is_not_a_success() {
    let mut all = vec![prompt("고쳐 줘")];
    all.extend(used("1", "apply_patch", "a.rs, b.rs", Some(false)));
    all.extend(used("2", "apply_patch", "b.rs", Some(false)));
    all.extend(used("3", "apply_patch", "", Some(false)));
    all.extend(used("4", "Bash", "npm test", None));
    let (id, worked) = ("4".into(), None);
    all.push(Entry::Hook(Hook::ToolFinished { id, worked }));
    all.push(stopped(Some(REPORT)));
    let c = chat(&all);
    let want = Seen {
        files: vec!["a.rs".into(), "b.rs".into()],
        commands: vec![Ran::new("npm test", End::Unheard)],
        away: false,
    };
    assert_eq!(c.report().unwrap().1, &want);
}

#[test]
fn time_away_is_told() {
    let notice = Entry::Notice { text: AWAY.into() };
    let c = chat(&[prompt("고쳐 줘"), notice, stopped(Some(REPORT))]);
    assert!(c.report().unwrap().1.away);
}

#[test]
fn old_records_still_open() {
    let old = r#"{"Hook":{"ToolFinished":{"id":"1"}}}"#;
    let e: Entry = serde_json::from_str(old).unwrap();
    let (id, worked) = ("1".into(), None);
    assert_eq!(e, Entry::Hook(Hook::ToolFinished { id, worked }));
}

#[test]
fn report_comes_back_after_replay() {
    let entries = [prompt("고쳐 줘"), stopped(Some(REPORT)), Entry::Taken];
    let again: Vec<Entry> = entries
        .iter()
        .map(|e| serde_json::from_str(&serde_json::to_string(e).unwrap()).unwrap())
        .collect();
    assert_eq!(chat(&again).items, chat(&entries).items);
    assert!(chat(&again).is_taken());
}
