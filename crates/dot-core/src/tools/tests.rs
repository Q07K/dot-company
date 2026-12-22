use super::*;
use crate::employee::EmployeeId;
use std::{collections::HashMap, sync::Mutex};

fn ssuk(tool: ToolId, model: Option<&str>) -> Employee {
    let mut e = Employee::new(
        EmployeeId::new("ssuk").unwrap(),
        "쑥".into(),
        "개발자".into(),
    );
    e.tool = tool;
    e.model = model.map(Into::into);
    e
}

fn local() -> LocalModel {
    LocalModel::new("집 서버", "http://localhost:8000/v1/", "qwen").unwrap()
}

fn launch(t: &Tools, e: &Employee) -> Launch {
    let dir = tempfile::tempdir().unwrap();
    t.launch(e, "", dir.path(), 4100).unwrap()
}

#[test]
fn old_files_still_open() {
    // 도구가 생기기 전에 저장한 직원은 Claude Code로 일함
    let mut v = serde_json::to_value(ssuk(ToolId::Codex, Some("m"))).unwrap();
    v.as_object_mut().unwrap().remove("tool");
    v.as_object_mut().unwrap().remove("model");
    let e: Employee = serde_json::from_value(v).unwrap();
    assert_eq!((e.tool, e.model), (ToolId::Claude, None));
    let t: Tools = serde_json::from_str(r#"{"version":1}"#).unwrap();
    assert_eq!(t, Tools::default());
}

#[test]
fn defaults_follow_the_settings_of_the_tool() {
    let t = Tools::default();
    let l = launch(&t, &ssuk(ToolId::Claude, None));
    assert_eq!(l.argv[0], "claude");
    assert!(l.env.is_empty());
    for part in ["--model", "--permission-mode"] {
        assert!(!l.argv.iter().any(|a| a == part), "{part}");
    }
    let l = launch(&t, &ssuk(ToolId::Codex, None));
    assert_eq!(l.argv[0], "codex");
    for part in ["-m", "--ask-for-approval", "--sandbox"] {
        assert!(!l.argv.iter().any(|a| a == part), "{part}");
    }
}

#[test]
fn chosen_model_program_and_rule_are_used() {
    let setup = Setup {
        model: Some("opus".into()),
        ask_always: true,
        program: Some(r"D:\bin\it.exe".into()),
    };
    let t = Tools {
        claude: setup.clone(),
        codex: setup,
        ..Tools::default()
    };
    let l = launch(&t, &ssuk(ToolId::Claude, None));
    assert_eq!(l.argv[0], r"D:\bin\it.exe");
    assert!(has(&l, ["--model", "opus"]) && has(&l, ["--permission-mode", "manual"]));
    let l = launch(&t, &ssuk(ToolId::Codex, None));
    assert_eq!(l.argv[0], r"D:\bin\it.exe");
    assert!(has(&l, ["-m", "opus"]) && has(&l, ["--ask-for-approval", "on-request"]));
    assert!(has(&l, ["--sandbox", "read-only"]));
}

fn has(l: &Launch, pair: [&str; 2]) -> bool {
    l.argv.windows(2).any(|w| w == pair)
}

#[test]
fn chosen_model_and_effort_of_an_employee_are_used() {
    let setup = Setup {
        model: Some("tool-model".into()),
        ..Setup::default()
    };
    let t = Tools {
        claude: setup.clone(),
        codex: setup,
        ..Tools::default()
    };
    let work = |tool| {
        let mut e = ssuk(tool, None);
        (e.engine, e.effort) = (Some("mine".into()), Some("xhigh".into()));
        launch(&t, &e)
    };
    let l = work(ToolId::Claude);
    assert!(has(&l, ["--model", "mine"]) && has(&l, ["--effort", "xhigh"]));
    // 도구실에서 정한 모델보다 직원의 것이 앞섬
    assert!(!l.argv.contains(&"tool-model".to_string()));
    let l = work(ToolId::Codex);
    assert!(has(&l, ["-m", "mine"]));
    assert!(has(&l, ["-c", r#"model_reasoning_effort="xhigh""#]));
    assert!(!l.argv.contains(&"tool-model".to_string()));
}

#[test]
fn effort_is_left_to_the_tool_when_not_chosen() {
    for tool in [ToolId::Claude, ToolId::Codex] {
        let argv = launch(&Tools::default(), &ssuk(tool, None)).argv;
        assert!(!argv.iter().any(|a| a.contains("effort")), "{argv:?}");
    }
}

/// 내 모델이 무엇을 받는지 모르므로 도구의 모델에서 고른 것을 넘기지 않음.
#[test]
fn local_model_gets_no_model_or_effort_of_the_tool() {
    let m = local();
    let t = Tools {
        models: vec![m.clone()],
        ..Tools::default()
    };
    for tool in [ToolId::Claude, ToolId::Codex] {
        let mut e = ssuk(tool, Some(&m.id));
        (e.engine, e.effort) = (Some("mine".into()), Some("max".into()));
        let argv = launch(&t, &e).argv;
        let leaks = |a: &String| a == "mine" || a.contains("effort");
        assert!(!argv.iter().any(leaks), "{argv:?}");
    }
}

#[test]
fn employee_can_ask_more_often_than_the_tool() {
    let count = |t: &Tools, e: &Employee, flag: &str| {
        let argv = launch(t, e).argv;
        argv.iter().filter(|a| *a == flag).count()
    };
    let strict = Setup {
        ask_always: true,
        ..Setup::default()
    };
    let strict = Tools {
        claude: strict.clone(),
        codex: strict,
        ..Tools::default()
    };
    for (tool, flag) in [
        (ToolId::Claude, "--permission-mode"),
        (ToolId::Codex, "--ask-for-approval"),
    ] {
        let mut e = ssuk(tool, None);
        // 직원의 기준으로 도구의 기준을 느슨하게 할 수 없음
        assert_eq!(count(&strict, &e, flag), 1);
        e.ask_always = true;
        assert_eq!(count(&Tools::default(), &e, flag), 1);
        assert_eq!(count(&strict, &e, flag), 1);
    }
}

#[test]
fn login_never_goes_to_a_local_model() {
    let m = local();
    let t = Tools {
        models: vec![m.clone()],
        ..Tools::default()
    };
    let l = launch(&t, &ssuk(ToolId::Claude, Some(&m.id)));
    assert_eq!(l.env["ANTHROPIC_BASE_URL"], "http://localhost:8000");
    // 비우지 않으면 사용자의 로그인 토큰이 그 주소로 감
    for key in ["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"] {
        assert_eq!(l.env[key], "", "{key}");
    }
    assert!(!l.env["ANTHROPIC_AUTH_TOKEN"].is_empty());
    for key in ["ANTHROPIC_MODEL", "ANTHROPIC_DEFAULT_HAIKU_MODEL"] {
        assert_eq!(l.env[key], "qwen", "{key}");
    }
    let l = launch(&t, &ssuk(ToolId::Codex, Some(&m.id)));
    let all = l.argv.join(" ");
    assert!(
        all.contains(r#"base_url="http://localhost:8000/v1""#),
        "{all}"
    );
    assert!(all.contains(r#"model_provider="dot-local""#), "{all}");
    assert!(!all.contains("requires_openai_auth"), "{all}");
}

#[test]
fn missing_model_or_tool_does_not_fall_back() {
    let dir = tempfile::tempdir().unwrap();
    let t = Tools::default();
    // 없어진 모델 대신 사용자의 계정으로 일하지 않음
    for e in [
        ssuk(ToolId::Claude, Some("gone")),
        ssuk(ToolId::Own("gone".into()), None),
    ] {
        assert!(t.launch(&e, "", dir.path(), 4100).is_err());
    }
}

#[test]
fn own_command_is_split_like_a_shell() {
    assert_eq!(
        words(r#"  "C:\Program Files\x\a.exe" --say "안녕 쑥"  b\c "#),
        [r"C:\Program Files\x\a.exe", "--say", "안녕 쑥", r"b\c"]
    );
    assert!(words("  ").is_empty());
}

#[test]
fn address_with_a_secret_is_refused() {
    let m = local();
    assert_eq!(m.address, "http://localhost:8000");
    for bad in [
        "localhost:1",
        "https://a.b",
        "http://",
        "http://me:pw@host",
        "http://host/v1?key=abc",
        "http://ho st",
    ] {
        assert!(LocalModel::new("a", bad, "m").is_err(), "{bad}");
    }
}

// ---------------------------------------------------------------- 확인

#[derive(Default)]
struct FakeProbe {
    says: HashMap<&'static str, &'static str>,
    posts: HashMap<&'static str, (u16, &'static str)>,
    asked: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl Probe for FakeProbe {
    fn find(&self, program: &str) -> Option<PathBuf> {
        let known = self.says.keys().any(|k| k.starts_with(program));
        known.then(|| program.into())
    }
    async fn run(&self, program: &Path, args: &[&str]) -> Option<String> {
        let line = format!("{} {}", program.display(), args.join(" "));
        self.says.get(line.as_str()).map(|s| s.to_string())
    }
    async fn ask(&self, url: &str, body: Option<Value>) -> Result<(u16, String), String> {
        let tools = body.is_some_and(|b| b["tools"].is_array());
        self.asked.lock().unwrap().push(format!("{url} {tools}"));
        match self.posts.iter().find(|(k, _)| url.ends_with(**k)) {
            Some((_, (code, text))) => Ok((*code, text.to_string())),
            None => Err("연결하지 못했어요".into()),
        }
    }
    async fn talk(&self, _: &Path, _: &[&str], _: &[&str], _: Option<&Path>, _: &mut dyn Talk) {}
}

/// 답할 때마다 한 줄 더 말하고, 셋을 들으면 끝냄.
struct Echo(Vec<String>);

impl Talk for Echo {
    fn open(&mut self) -> Vec<String> {
        vec!["하나".into()]
    }
    fn hear(&mut self, line: &str) -> Vec<String> {
        self.0.push(line.into());
        vec![format!("다음 {}", self.0.len())]
    }
    fn is_done(&self) -> bool {
        self.0.len() == 3
    }
}

/// 진짜 프로그램과 한글로 말을 주고받음. `sort`가 아니라 말마다 답하는 것이 필요해 PowerShell을 씀.
#[tokio::test]
async fn talk_goes_line_by_line_and_ends() {
    let shell = ThisPc.find("powershell").unwrap();
    let echo = "[Console]::InputEncoding=[Text.UTF8Encoding]::new(); [Console]::OutputEncoding=[Text.UTF8Encoding]::new(); while($null -ne ($l=[Console]::In.ReadLine())){ [Console]::Out.WriteLine(\"<$l>\") }";
    let mut t = Echo(vec![]);
    ThisPc
        .talk(&shell, &["-NoProfile", "-Command", echo], &[], None, &mut t)
        .await;
    assert_eq!(t.0, ["<하나>", "<다음 1>", "<다음 2>"]);
}

#[tokio::test]
async fn talk_with_a_program_that_leaves_at_once_ends() {
    let shell = ThisPc.find("cmd").unwrap();
    let mut t = Echo(vec![]);
    ThisPc
        .talk(&shell, &["/c", "exit"], &[], None, &mut t)
        .await;
    assert!(t.0.is_empty());
    ThisPc
        .talk(Path::new("없는 프로그램"), &[], &[], None, &mut t)
        .await;
    assert!(t.0.is_empty());
}

#[tokio::test]
async fn talk_can_leave_out_a_variable() {
    let shell = ThisPc.find("powershell").unwrap();
    let show = "while($null -ne [Console]::In.ReadLine()){ [Console]::Out.WriteLine([bool]$env:SystemDrive) }";
    let args = ["-NoProfile", "-Command", show];
    let (mut with, mut without) = (Echo(vec![]), Echo(vec![]));
    tokio::join!(
        ThisPc.talk(&shell, &args, &[], None, &mut with),
        ThisPc.talk(&shell, &args, &["SystemDrive"], None, &mut without),
    );
    assert_eq!((&*with.0[0], &*without.0[0]), ("True", "False"));
}

#[tokio::test]
async fn check_reads_only_what_it_needs() {
    let p = FakeProbe {
        says: [
            ("claude --version", "2.1.318 (Claude Code)\n"),
            (
                "claude auth status",
                r#"{"loggedIn": true, "email": "someone@example.com"}"#,
            ),
            ("codex --version", "codex-cli 0.170.0"),
            ("codex login status", "Not logged in"),
            ("git --version", "git version 2.50.0"),
        ]
        .into(),
        ..FakeProbe::default()
    };
    let t = Tools {
        own: vec![OwnTool {
            id: "a".into(),
            name: "내 도구".into(),
            command: "mine --go".into(),
        }],
        ..Tools::default()
    };
    let s = check(&p, &t).await;
    let claude = &s.tools[&ToolId::Claude];
    assert_eq!(claude.version.as_deref(), Some("2.1.318"));
    assert_eq!(claude.login, Some(true));
    let codex = &s.tools[&ToolId::Codex];
    assert_eq!(codex.version.as_deref(), Some("0.170.0"));
    assert_eq!(codex.login, Some(false));
    assert_eq!(s.tools[&ToolId::Own("a".into())].program, None);
    assert_eq!(s.git.as_deref(), Some("2.50.0"));
    assert!(!format!("{s:?}").contains("example.com"));
}

#[tokio::test]
async fn unreadable_login_is_not_called_logged_out() {
    let p = FakeProbe {
        says: [("claude --version", "3.0.0"), ("claude auth status", "??")].into(),
        ..FakeProbe::default()
    };
    let s = check(&p, &Tools::default()).await;
    assert_eq!(s.tools[&ToolId::Claude].login, None);
    assert_eq!(s.tools[&ToolId::Codex], ToolState::default());
}

#[tokio::test]
async fn model_check_asks_with_tools() {
    let p = FakeProbe {
        posts: [
            (
                "/v1/models",
                (200, r#"{"data":[{"id":"qwen"},{"id":"gemma"}]}"#),
            ),
            ("/v1/messages", (200, "{}")),
            (
                "/v1/responses",
                (
                    400,
                    r#"{"error":{"message":"gemma does not support tools"}}"#,
                ),
            ),
        ]
        .into(),
        ..FakeProbe::default()
    };
    let s = check_model(&p, &local()).await;
    assert_eq!(s.names, Ok(vec!["qwen".into(), "gemma".into()]));
    assert_eq!((s.claude, s.codex), (Fit::Works, Fit::NoTools));
    let asked = p.asked.lock().unwrap().clone();
    assert!(asked.contains(&"http://localhost:8000/v1/messages true".into()));
    assert!(asked.contains(&"http://localhost:8000/v1/responses true".into()));
}

#[tokio::test]
async fn unreachable_model_is_asked_only_once() {
    let p = FakeProbe::default();
    let s = check_model(&p, &local()).await;
    assert!(s.names.is_err());
    assert!(matches!(s.claude, Fit::Failed(_)));
    assert_eq!(p.asked.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn model_without_that_door() {
    let p = FakeProbe {
        posts: [
            ("/v1/models", (200, r#"{"data":[]}"#)),
            ("/v1/messages", (404, "404 page not found")),
            ("/v1/responses", (500, r#"{"error":"그런 모델이 없음"}"#)),
        ]
        .into(),
        ..FakeProbe::default()
    };
    let s = check_model(&p, &local()).await;
    assert_eq!(s.claude, Fit::NoDoor);
    assert_eq!(s.codex, Fit::Failed("그런 모델이 없음".into()));
}

#[test]
fn saved_path_is_filled_in() {
    let known = |n: &str| (n == "HOME_DIR").then(|| r"C:\me".to_string());
    assert_eq!(
        fill_in(r"%HOME_DIR%\bin;C:\x;%GONE%\y;50%", known),
        r"C:\me\bin;C:\x;%GONE%\y;50%"
    );
}

#[test]
fn login_saved_for_the_user_is_used_when_the_app_does_not_have_it() {
    let has = |n: &str| n == "ANTHROPIC_API_KEY";
    let saved = |n: &str| n.contains("ANTHROPIC").then(|| "x".to_string());
    let more: Vec<_> = missing_env(has, saved).map(|(n, _)| n).collect();
    assert_eq!(more, ["ANTHROPIC_BASE_URL"]);
}
