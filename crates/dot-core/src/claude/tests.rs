use super::*;
use crate::employee::{Employee, EmployeeId};
use serde_json::{Value, json};

const SESSION: &str = "8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60";

fn ssuk() -> Employee {
    let id = EmployeeId::new("ssuk").unwrap();
    let mut e = Employee::new(id, "쑥".into(), "개발자".into());
    e.session = SESSION.parse().unwrap();
    e.hook_token = "열쇠아님-abc123".into();
    e
}

fn hook(name: &str, more: Value) -> Hook {
    let mut v = json!({"session_id": SESSION, "cwd": r"C:\work", "hook_event_name": name});
    v.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let call = parse_hook(v.to_string().as_bytes()).unwrap();
    assert_eq!(call.session.to_string(), SESSION);
    call.hook
}

fn asked(tool: &str, input: Value) -> Change {
    match hook(
        "PermissionRequest",
        json!({"tool_name": tool, "tool_input": input}),
    ) {
        Hook::Ask(a) => {
            assert_eq!(a.tool, tool);
            a.change
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn first_launch_and_resume() {
    let files = HookFiles {
        settings: r"C:\d\settings.json".into(),
        role: r"C:\d\role.md".into(),
    };
    let mut e = ssuk();
    let rest = [
        SESSION,
        "--append-system-prompt-file",
        r"C:\d\role.md",
        "--settings",
        r"C:\d\settings.json",
    ];
    assert_eq!(
        launch_argv(&e, &files),
        [&["--session-id"][..], &rest].concat()
    );
    e.has_talked = true;
    assert_eq!(launch_argv(&e, &files), [&["--resume"][..], &rest].concat());
}

#[test]
fn role_file_has_the_role_text() {
    let dir = tempfile::tempdir().unwrap();
    let role = "당신의 이름은 쑥";
    let f = write_hook_files(dir.path(), role, &ssuk(), 4100, &Default::default()).unwrap();
    assert_eq!(std::fs::read_to_string(&f.role).unwrap(), role);
}

#[test]
fn settings_point_to_this_employee() {
    let dir = tempfile::tempdir().unwrap();
    let f = write_hook_files(dir.path(), "", &ssuk(), 4100, &Default::default()).unwrap();
    let v: Value = serde_json::from_slice(&std::fs::read(&f.settings).unwrap()).unwrap();
    let hooks = v["hooks"].as_object().unwrap();
    let mut names: Vec<_> = hooks.keys().map(String::as_str).collect();
    names.sort_unstable();
    let want = [
        "MessageDisplay",
        "PermissionRequest",
        "PostToolUse",
        "PostToolUseFailure",
        "PreToolUse",
        "Stop",
        "UserPromptSubmit",
    ];
    assert_eq!(names, want);
    for (name, groups) in hooks {
        let h = &groups[0]["hooks"][0];
        assert_eq!(h["type"], "http");
        assert_eq!(h["url"], "http://127.0.0.1:4100/hook/ssuk");
        assert_eq!(h["headers"]["x-dot-token"], "열쇠아님-abc123");
        let limit = if name == "PermissionRequest" {
            86400
        } else {
            5
        };
        assert_eq!(h["timeout"], limit, "{name}");
    }
}

#[test]
fn parses_edit_request() {
    let edit = json!({"file_path": r"C:\work\calc.py", "old_string": "    return a - b", "new_string": "    return a + b", "replace_all": false});
    let want = |everywhere| Change::Edit {
        file: r"C:\work\calc.py".into(),
        old: "    return a - b".into(),
        new: "    return a + b".into(),
        everywhere,
    };
    assert_eq!(asked("Edit", edit.clone()), want(false));
    let mut all = edit;
    all["replace_all"] = json!(true);
    assert_eq!(asked("Edit", all), want(true));
}

#[test]
fn parses_command_request() {
    assert_eq!(
        asked(
            "Bash",
            json!({"command": "npm install", "description": "Install packages"})
        ),
        Change::Command {
            command: "npm install".into(),
            why: Some("Install packages".into())
        }
    );
}

#[test]
fn unknown_tool_keeps_everything() {
    let same_json = |tool, input: Value| match asked(tool, input.clone()) {
        Change::Other { json } => assert_eq!(serde_json::from_str::<Value>(&json).unwrap(), input),
        other => panic!("{other:?}"),
    };
    same_json(
        "mcp__shop__refund",
        json!({"order": 42, "note": {"to": "손님"}}),
    );
    // 아는 도구라도 화면에 못 보여 줄 내용이 섞이면 받은 그대로 보여 줌
    same_json(
        "Bash",
        json!({"command": "ls", "dangerouslyDisableSandbox": true}),
    );
}

#[test]
fn question_needs_tool_screen() {
    for tool in ["AskUserQuestion", "ExitPlanMode"] {
        assert_eq!(
            asked(tool, json!({"questions": []})),
            Change::NeedsToolScreen
        );
    }
}

#[test]
fn reads_talk_and_steps() {
    assert_eq!(
        hook("UserPromptSubmit", json!({"prompt": "안녕"})),
        Hook::Prompt {
            text: "안녕".into()
        }
    );
    assert_eq!(
        hook(
            "MessageDisplay",
            json!({"message_id": "m1", "index": 2, "final": true, "delta": "끝"})
        ),
        Hook::Said {
            message_id: "m1".into(),
            index: 2,
            done: true,
            delta: "끝".into()
        }
    );
    let started = |tool: &str, input| {
        hook(
            "PreToolUse",
            json!({"tool_name": tool, "tool_use_id": "u1", "tool_input": input}),
        )
    };
    let want = |tool: &str, target: &str| Hook::ToolStarted {
        id: "u1".into(),
        tool: tool.into(),
        target: target.into(),
    };
    assert_eq!(
        started("Read", json!({"file_path": r"C:\work\src\calc.py"})),
        want("Read", "calc.py")
    );
    assert_eq!(
        started("Bash", json!({"command": "npm test\necho 끝"})),
        want("Bash", "npm test")
    );
    assert_eq!(
        hook("PostToolUse", json!({"tool_use_id": "u1"})),
        Hook::ToolFinished {
            id: "u1".into(),
            worked: Some(true)
        }
    );
    assert_eq!(
        hook("PostToolUseFailure", json!({"tool_use_id": "u1"})),
        Hook::ToolFinished {
            id: "u1".into(),
            worked: Some(false)
        }
    );
    assert_eq!(
        hook("Stop", json!({"last_assistant_message": "다 했어요"})),
        Hook::Stopped {
            last: Some("다 했어요".into())
        }
    );
}

/// Codex는 실패한 명령도 `PostToolUse`로 알림. 성공으로 보이면 안 됨.
#[test]
fn codex_does_not_say_how_a_command_ended() {
    let ended = |tool: &str| {
        let body = json!({"turn_id": "t1", "tool_use_id": "u1", "tool_name": tool});
        match hook("PostToolUse", body) {
            Hook::ToolFinished { worked, .. } => worked,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(ended("Bash"), None);
    assert_eq!(ended("apply_patch"), Some(true));
}

#[test]
fn codex_patch_shows_its_files() {
    let patch = "*** Begin Patch\n*** Update File: src/a.rs\n@@\n-*** Add File: no.rs\n+x\n*** Add File: C:\\work\\b.rs\n+y\n*** End Patch";
    let input = json!({"command": patch});
    let body = json!({"tool_name": "apply_patch", "tool_use_id": "u1", "tool_input": input});
    let Hook::ToolStarted { target, .. } = hook("PreToolUse", body) else {
        panic!()
    };
    assert_eq!(target, "a.rs, b.rs");
}

#[test]
fn unknown_event_is_other() {
    assert_eq!(hook("SomethingNew", json!({"x": 1})), Hook::Other);
    assert!(parse_hook(b"not json").is_err());
}

#[test]
fn pasted_prompt_loses_its_wrapping() {
    let prompt = |text: &str| match hook("UserPromptSubmit", json!({"prompt": text})) {
        Hook::Prompt { text } => text,
        other => panic!("{other:?}"),
    };
    let long = "[dot-company 회의 1-1] 가\n\n- 나";
    let wrapped =
        format!("\n\n<pasted_content id=\"b4e4\">\n{long}\n</pasted_content id=\"b4e4\">\n");
    assert_eq!(prompt(&wrapped), long);
    // 일부만 붙여 넣은 글은 그대로 둠
    let part = format!("이거 봐{wrapped}");
    assert_eq!(prompt(&part), part);
    assert_eq!(prompt("그냥 한 말"), "그냥 한 말");
}
