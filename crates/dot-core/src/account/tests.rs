use super::*;
use serde_json::json;

/// 도구가 한 말을 차례로 들려주고, 앱이 한 말을 모음.
fn play(t: &mut dyn Talk, heard: &[Value]) -> Vec<Value> {
    let mut said = t.open();
    for v in heard {
        assert!(!t.is_done(), "끝난 뒤에 더 들음: {v}");
        said.extend(t.hear(&v.to_string()));
    }
    let read = |s: &String| serde_json::from_str(s).unwrap();
    said.iter().map(read).collect()
}

fn window(name: &str, used: u32, resets: i64) -> Window {
    Window {
        name: name.into(),
        used,
        resets: Some(resets),
    }
}

// ---------------------------------------------------------------- Claude Code

pub(crate) fn hello(account: Value) -> Value {
    json!({"type": "control_response", "response": {"subtype": "success", "request_id": "1", "response": {
        "commands": [
            {"name": "clear", "builtin": true}, {"name": "usage", "builtin": true},
            {"name": "release-note", "description": "릴리스 노트를 씀 (project)"},
        ],
        "models": [
            {"value": "default", "resolvedModel": "claude-opus-5-5", "displayName": "Default",
             "supportedEffortLevels": ["low", "high"]},
            {"value": "opus", "resolvedModel": "claude-opus-5-5", "displayName": "Opus 5.5",
             "supportedEffortLevels": ["low", "medium", "high", "xhigh", "max"]},
            {"value": "claude-haiku-4-5", "resolvedModel": "claude-haiku-4-5", "displayName": "Haiku 4.5"},
        ],
        "account": account,
    }}})
}

fn plan() -> Value {
    json!({"email": "someone@example.com", "organization": "비밀 조직", "apiProvider": "firstParty"})
}

fn usage(rate_limits: Value) -> Value {
    json!({"type": "assistant", "message": {"model": "<synthetic>"},
        "local_command_run": {"command": "usage"},
        "usage_report": {"session": {}, "rate_limits": rate_limits}})
}

fn result() -> Value {
    json!({"type": "result", "num_turns": 0, "local_command": "usage"})
}

#[test]
fn claude_tells_models_and_limits() {
    let mut t = ClaudeTalk::default();
    let limits = json!({"limits": [
        {"kind": "session", "group": "session", "percent": 39, "resets_at": "2026-12-22T15:40:00+00:00"},
        {"kind": "weekly_all", "group": "weekly", "percent": 61.6, "resets_at": "2026-12-25T01:00:00Z"},
        {"kind": "weekly_scoped", "group": "weekly", "percent": 32, "resets_at": null,
         "scope": {"model": {"display_name": "Fable"}}},
    ]});
    let said = play(
        &mut t,
        &[
            hello(plan()),
            json!({"type": "system", "subtype": "init", "model": "claude-haiku-4-5"}),
            usage(limits),
            result(),
        ],
    );
    assert!(t.is_done());
    assert_eq!(said.len(), 2);
    assert_eq!(said[0]["request"]["subtype"], "initialize");
    assert_eq!(said[1]["message"]["content"], "/usage");
    let a = t.answer();
    let names: Vec<_> = a.models.iter().map(|m| (&*m.name, &*m.label)).collect();
    // "default"는 도구 설정대로와 헷갈리므로 고를 것에 넣지 않음
    assert_eq!(
        names,
        [("opus", "Opus 5.5"), ("claude-haiku-4-5", "Haiku 4.5")]
    );
    assert_eq!(a.now.as_deref(), Some("claude-haiku-4-5"));
    let mut fable = window("일주일 · Fable", 32, 0);
    fable.resets = None;
    let want = vec![
        window("5시간", 39, 1_797_954_000),
        window("일주일", 62, 1_798_160_400),
        fable,
    ];
    assert_eq!(a.limits, Limits::Known(want));
    let all = format!("{a:?}");
    assert!(
        !all.contains("example.com") && !all.contains("비밀"),
        "{all}"
    );
}

#[test]
fn claude_that_answers_without_limits_did_answer() {
    let mut t = ClaudeTalk::default();
    let said = json!({"type": "assistant", "message": {}});
    play(&mut t, &[hello(plan()), said, result()]);
    let why = "Claude Code가 한도를 알려 주지 않았어요";
    assert_eq!(t.answer().limits, Limits::Unknown(why.into()));
}

/// 명령으로 알아듣지 못하면 모델에게 하는 말이 되어 사용량을 씀.
#[test]
fn usage_is_not_said_to_a_claude_that_does_not_know_it() {
    let mut v = hello(plan());
    v["response"]["response"]["commands"] = json!([{"name": "usage", "builtin": false}]);
    let mut t = ClaudeTalk::default();
    assert_eq!(play(&mut t, &[v]).len(), 1);
    assert!(t.is_done());
    let a = t.answer();
    assert!(matches!(a.limits, Limits::Unknown(_)));
    assert_eq!(a.models.len(), 2);
}

#[test]
fn claude_without_a_plan_is_not_shown_as_zero() {
    let answer = |account: Value| {
        let mut t = ClaudeTalk::default();
        let said = play(&mut t, &[hello(account)]);
        assert_eq!((said.len(), t.is_done()), (1, true));
        t.answer().limits
    };
    let key = json!({"tokenSource": "none", "apiKeySource": "ANTHROPIC_API_KEY", "apiProvider": "firstParty"});
    assert_eq!(answer(key), Limits::NoPlan);
    let out = json!({"tokenSource": "none", "apiProvider": "firstParty"});
    assert_eq!(answer(out), Limits::LoggedOut);
    assert_eq!(answer(json!({"apiProvider": "bedrock"})), Limits::NoPlan);
}

#[test]
fn claude_that_could_not_fetch_is_unknown() {
    for limits in [
        json!(null),
        json!({"limits": []}),
        json!({"limits": [{"kind": "session"}]}),
    ] {
        let mut t = ClaudeTalk::default();
        play(&mut t, &[hello(plan()), usage(limits.clone()), result()]);
        assert!(matches!(t.answer().limits, Limits::Unknown(_)), "{limits}");
    }
    // 말이 끊겨도 같음
    assert!(matches!(
        ClaudeTalk::default().answer().limits,
        Limits::Unknown(_)
    ));
}

// ---------------------------------------------------------------- Codex

fn codex(account: Value, limits: Value) -> Answer {
    let mut t = CodexTalk::default();
    let said = play(
        &mut t,
        &[
            json!({"id": 1, "result": {"codexHome": "x"}}),
            json!({"method": "remoteControl/status/changed", "params": {}}),
            json!({"id": 4, "result": {"data": [
                {"model": "gpt-6-sol", "displayName": "GPT-6-Sol", "hidden": false, "isDefault": true,
                 "supportedReasoningEfforts": [{"reasoningEffort": "low"}, {"reasoningEffort": "ultra"}]},
                {"model": "gpt-reserve", "displayName": "GPT-Reserve", "hidden": true, "isDefault": false,
                 "supportedReasoningEfforts": []},
            ]}}),
            json!({"id": 5, "result": {"config": {"model": null}}}),
            limits,
            json!({"id": 2, "result": account}),
        ],
    );
    assert!(t.is_done());
    let methods: Vec<_> = said.iter().filter_map(|s| s["method"].as_str()).collect();
    let want = [
        "initialize",
        "initialized",
        "account/read",
        "account/rateLimits/read",
        "model/list",
        "config/read",
    ];
    assert_eq!(methods, want);
    t.answer()
}

fn chatgpt() -> Value {
    json!({"account": {"type": "chatgpt", "email": "someone@example.com", "planType": "plus"}, "requiresOpenaiAuth": true})
}

#[test]
fn codex_tells_models_and_limits() {
    let main = json!({"limitId": "codex", "limitName": null,
        "primary": {"usedPercent": 0, "windowDurationMins": 300, "resetsAt": 100},
        "secondary": {"usedPercent": 50, "windowDurationMins": 10080, "resetsAt": 200}});
    let other = json!({"limitId": "a-other", "limitName": "Luna",
        "primary": {"usedPercent": 7, "windowDurationMins": 1440, "resetsAt": 300}, "secondary": null});
    let limits = json!({"id": 3, "result": {"accountId": "acct-1", "rateLimits": main,
        "rateLimitsByLimitId": {"a-other": other, "codex": main}}});
    let a = codex(chatgpt(), limits);
    assert_eq!(a.models.len(), 1);
    assert_eq!(a.models[0].efforts, ["low", "ultra"]);
    assert_eq!(a.now.as_deref(), Some("gpt-6-sol"));
    let want = vec![
        window("5시간", 0, 100),
        window("일주일", 50, 200),
        window("Luna · 1일", 7, 300),
    ];
    assert_eq!(a.limits, Limits::Known(want));
    let all = format!("{a:?}");
    assert!(
        !all.contains("example.com") && !all.contains("acct-1"),
        "{all}"
    );
}

#[test]
fn codex_without_a_plan_is_not_shown_as_zero() {
    let refused = json!({"id": 3, "error": {"code": -32600, "message": "authentication required"}});
    let limits = |account: Value| codex(account, refused.clone()).limits;
    let out = json!({"account": null, "requiresOpenaiAuth": true});
    assert_eq!(limits(out), Limits::LoggedOut);
    let own = json!({"account": null, "requiresOpenaiAuth": false});
    assert_eq!(limits(own), Limits::NoPlan);
    let key = json!({"account": {"type": "apiKey"}, "requiresOpenaiAuth": true});
    assert_eq!(limits(key), Limits::NoPlan);
    assert!(matches!(limits(chatgpt()), Limits::Unknown(_)));
}

// ---------------------------------------------------------------- 계정

fn answer(limits: Limits) -> Answer {
    let model = |name: &str, full: &str, efforts: &[&str]| ToolModel {
        name: name.into(),
        label: name.into(),
        full: Some(full.into()),
        efforts: efforts.iter().map(|e| e.to_string()).collect(),
    };
    Answer {
        models: vec![
            model("opus", "claude-opus-5-5", &["low", "max"]),
            model("old", "claude-old", &[]),
        ],
        now: Some("claude-opus-5-5".into()),
        limits,
        by_login: false,
    }
}

#[test]
fn efforts_are_those_of_the_model() {
    let a = Account::new(answer(Limits::NoPlan), 0, None);
    assert_eq!(a.efforts(Some("opus")), ["low", "max"]);
    assert_eq!(a.efforts(Some("claude-opus-5-5")), ["low", "max"]);
    // 고르지 않으면 도구가 지금 쓰는 모델
    assert_eq!(a.efforts(None), ["low", "max"]);
    assert!(a.efforts(Some("old")).is_empty());
    assert!(a.efforts(Some("모르는 것")).is_empty());
}

#[test]
fn last_known_limits_stay_with_their_time_when_asking_fails() {
    let known = vec![window("5시간", 39, 900)];
    let first = Account::new(answer(Limits::Known(known.clone())), 100, None);
    assert_eq!(first.seen, Some((known.clone(), 100)));
    let failed = || Answer {
        limits: Limits::Unknown("까닭".into()),
        ..Answer::default()
    };
    let second = Account::new(failed(), 200, Some(&first));
    assert_eq!(second.seen, Some((known.clone(), 100)));
    assert_eq!(second.asked, 200);
    assert_eq!(second.limits, Limits::Unknown("까닭".into()));
    // 모델 목록도 잃지 않음
    assert_eq!(second.models, first.models);
    assert_eq!(second.now, first.now);
    let third = Account::new(failed(), 300, Some(&second));
    assert_eq!(third.seen, Some((known, 100)));
    // 로그아웃했으면 옛 계정의 값을 보이지 않음
    let out = Account::new(answer(Limits::LoggedOut), 400, Some(&third));
    assert_eq!(out.seen, None);
}

#[test]
fn time_is_read_in_any_zone() {
    let want = Some(1_797_954_000);
    for text in [
        "2026-12-22T15:40:00Z",
        "2026-12-22T15:40:00+00:00",
        "2026-12-22T15:40:00.123456+00:00",
        "2026-12-23T00:40:00+09:00",
        "2026-12-22T10:10:00-05:30",
    ] {
        assert_eq!(seconds(text), want, "{text}");
    }
    assert_eq!(seconds("2024-02-29T00:00:00Z"), Some(1_709_164_800));
    for bad in [
        "",
        "내일",
        "2026-12-22",
        "2026-13-22T15:40:00Z",
        "2026-12-22T15:40:00",
    ] {
        assert_eq!(seconds(bad), None, "{bad}");
    }
}
