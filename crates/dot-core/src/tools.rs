//! 도구실: 직원이 쓰는 도구와 모델. 건물 전체가 같이 씀.
//!
//! 비밀번호, 토큰, API 키는 받지도 저장하지도 않음. 로그인은 도구의 화면에서 사람이 함.

use crate::{
    account::Talk,
    claude::{self, write_hook_files},
    codex,
    company::Refused,
    employee::Employee,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use uuid::Uuid;
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
};

const VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ToolId {
    #[default]
    Claude,
    Codex,
    /// 실행 명령을 직접 적은 도구. 채팅으로 답을 받을 길이 없음.
    Own(String),
}

impl ToolId {
    /// 채팅으로 답이 오는 도구인지.
    pub fn answers(&self) -> bool {
        !matches!(self, Self::Own(_))
    }
}

/// 비어 있는 것은 도구의 설정을 따름.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub model: Option<String>,
    /// 고치거나 실행할 때마다 물음.
    pub ask_always: bool,
    pub program: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnTool {
    pub id: String,
    pub name: String,
    pub command: String,
}

impl OwnTool {
    pub fn new(name: &str, command: &str) -> Self {
        Self {
            id: new_id(),
            name: name.trim().into(),
            command: command.trim().into(),
        }
    }
}

/// 사용자가 띄운 모델 서버의 모델 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModel {
    pub id: String,
    pub name: String,
    /// `http://주소:포트`. 뒤의 `/v1`은 뗌.
    pub address: String,
    pub model: String,
    /// 마지막으로 확인한 것.
    #[serde(default)]
    pub checked: Option<ModelState>,
}

impl LocalModel {
    pub fn new(name: &str, address: &str, model: &str) -> Result<Self, Refused> {
        let address = address.trim().trim_end_matches('/');
        let address = address.strip_suffix("/v1").unwrap_or(address);
        let host = address.strip_prefix("http://").unwrap_or_default();
        // 주소에 섞인 비밀번호나 열쇠를 저장하지 않음
        if host.is_empty() || host.contains(['@', '?', '#', '"', '\\']) || has_space(host) {
            return Err(Refused::BadAddress);
        }
        Ok(Self {
            id: new_id(),
            name: name.trim().into(),
            address: address.into(),
            model: model.trim().into(),
            checked: None,
        })
    }

    /// 이 도구로 일할 수 있다고 확인했는지.
    pub fn fits(&self, tool: &ToolId) -> bool {
        let Some(c) = &self.checked else { return false };
        match tool {
            ToolId::Claude => c.claude == Fit::Works,
            ToolId::Codex => c.codex == Fit::Works,
            ToolId::Own(_) => false,
        }
    }
}

fn has_space(s: &str) -> bool {
    s.chars().any(char::is_whitespace)
}

fn new_id() -> String {
    Uuid::new_v4().simple().to_string()[..8].into()
}

/// `tools.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tools {
    pub version: u32,
    #[serde(default)]
    pub claude: Setup,
    #[serde(default)]
    pub codex: Setup,
    #[serde(default)]
    pub own: Vec<OwnTool>,
    #[serde(default)]
    pub models: Vec<LocalModel>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            version: VERSION,
            claude: Setup::default(),
            codex: Setup::default(),
            own: vec![],
            models: vec![],
        }
    }
}

/// 직원을 실행하는 방법.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub argv: Vec<String>,
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolOrder {
    /// 모든 도구를 다시 확인함.
    Check,
    /// 모델 목록과 사용 한도만 다시 물어봄.
    Limits,
    Setup(ToolId, Setup),
    AddOwn {
        name: String,
        command: String,
    },
    RemoveOwn(String),
    AddModel {
        name: String,
        address: String,
        model: String,
    },
    RemoveModel(String),
    /// 모델에 짧은 말을 걸어 봄.
    CheckModel(String),
    /// 도구를 앱 안 터미널에서 엶.
    Open {
        tool: ToolId,
        login: bool,
    },
    Close,
}

impl Tools {
    pub fn is_readable(&self) -> bool {
        self.version == VERSION
    }

    pub fn setup(&self, tool: &ToolId) -> Option<&Setup> {
        match tool {
            ToolId::Claude => Some(&self.claude),
            ToolId::Codex => Some(&self.codex),
            ToolId::Own(_) => None,
        }
    }

    pub fn name(&self, tool: &ToolId) -> &str {
        match tool {
            ToolId::Claude => "Claude Code",
            ToolId::Codex => "Codex",
            ToolId::Own(id) => self.own(id).map_or("없어진 도구", |o| &o.name),
        }
    }

    pub fn all(&self) -> Vec<ToolId> {
        let own = self.own.iter().map(|o| ToolId::Own(o.id.clone()));
        [ToolId::Claude, ToolId::Codex]
            .into_iter()
            .chain(own)
            .collect()
    }

    fn own(&self, id: &str) -> Option<&OwnTool> {
        self.own.iter().find(|o| o.id == id)
    }

    pub fn model(&self, id: &str) -> Option<&LocalModel> {
        self.models.iter().find(|m| m.id == id)
    }

    /// 프로그램과, 직접 적은 명령이면 그 인자.
    pub fn command(&self, tool: &ToolId) -> Vec<String> {
        let own = match tool {
            ToolId::Own(id) => return self.own(id).map(|o| words(&o.command)).unwrap_or_default(),
            ToolId::Claude => "claude",
            ToolId::Codex => "codex",
        };
        let chosen = self.setup(tool).and_then(|s| s.program.as_ref());
        vec![chosen.map_or(own.into(), |p| p.display().to_string())]
    }

    /// 직원이 쓸 파일을 `dir`에 쓰고 실행하는 방법을 돌려줌. `role`은 직원에게 알릴 글.
    pub fn launch(
        &self,
        e: &Employee,
        role: &str,
        dir: &Path,
        port: u16,
    ) -> Result<Launch, String> {
        let local = match &e.model {
            // 없어진 모델 대신 사용자의 계정으로 일하면 안 됨
            Some(id) => Some(self.model(id).ok_or("쓰던 모델이 도구실에 없어요")?),
            None => None,
        };
        let mut argv = self.command(&e.tool);
        if argv.is_empty() {
            return Err("쓰던 도구가 도구실에 없어요".into());
        }
        let mut env = BTreeMap::new();
        let setup = self.setup(&e.tool).cloned().unwrap_or_default();
        let ask_always = setup.ask_always || e.ask_always;
        // 내 모델이 무엇을 받는지는 모름. 도구의 모델에서 고른 것을 넘기지 않음
        let own = |chosen: &Option<String>| chosen.clone().filter(|_| local.is_none());
        let engine = own(&e.engine).or(own(&setup.model));
        let effort = own(&e.effort);
        let mut add = |all: &[&str]| argv.extend(all.iter().map(|s| s.to_string()));
        match &e.tool {
            ToolId::Claude => {
                if let Some(m) = local {
                    env = claude_env(m);
                }
                let files = write_hook_files(dir, role, e, port, &env);
                let files = files.map_err(|e| e.to_string())?;
                add(&as_refs(&claude::launch_argv(e, &files)));
                if let Some(m) = &engine {
                    add(&["--model", m]);
                }
                if let Some(level) = &effort {
                    add(&["--effort", level]);
                }
                if ask_always {
                    add(&["--permission-mode", "manual"]);
                }
            }
            ToolId::Codex => {
                let desk = codex::write_desk(dir, e, port).map_err(|e| e.to_string())?;
                env.insert(codex::DESK.into(), desk.display().to_string());
                let me = std::env::current_exe().map_err(|e| e.to_string())?;
                add(&as_refs(&codex::launch_argv(e, role, &me)));
                if let Some(m) = local {
                    let (name, url) = (
                        codex::quoted(&m.name),
                        codex::quoted(&format!("{}/v1", m.address)),
                    );
                    let provider = format!(
                        r#"model_providers.dot-local={{name={name},base_url={url},wire_api="responses"}}"#
                    );
                    add(&["-c", r#"model_provider="dot-local""#, "-c", &provider]);
                }
                if let Some(m) = local.map(|m| &m.model).or(engine.as_ref()) {
                    add(&["-m", m]);
                }
                if let Some(level) = &effort {
                    let level = format!("model_reasoning_effort={}", codex::quoted(level));
                    add(&["-c", &level]);
                }
                if ask_always {
                    add(&["--ask-for-approval", "on-request", "--sandbox", "read-only"]);
                }
            }
            ToolId::Own(_) => {}
        }
        Ok(Launch { argv, env })
    }
}

fn as_refs(all: &[String]) -> Vec<&str> {
    all.iter().map(String::as_str).collect()
}

/// 주소만 바꾸면 사용자의 로그인 토큰이 그 주소로 감. 로그인을 비우고 뜻 없는 값을 넣음.
fn claude_env(m: &LocalModel) -> BTreeMap<String, String> {
    let empty = [
        "CLAUDE_CODE_OAUTH_TOKEN",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_CUSTOM_HEADERS",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
    ];
    // 뒤에서 쓰는 작은 모델도 이 서버에서 찾게 함
    let model = [
        "ANTHROPIC_MODEL",
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    ];
    let mut env: BTreeMap<_, _> = empty.map(|k| (k.to_string(), String::new())).into();
    env.extend(model.map(|k| (k.to_string(), m.model.clone())));
    env.insert("ANTHROPIC_BASE_URL".into(), m.address.clone());
    env.insert("ANTHROPIC_AUTH_TOKEN".into(), "dot-company".into());
    env
}

/// 명령을 띄어쓰기로 나눔. 큰따옴표 안은 나누지 않음.
fn words(command: &str) -> Vec<String> {
    let (mut all, mut now, mut quoted) = (vec![], None::<String>, false);
    for c in command.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                now.get_or_insert_default();
            }
            c if c.is_whitespace() && !quoted => all.extend(now.take()),
            c => now.get_or_insert_default().push(c),
        }
    }
    all.extend(now);
    all
}

// ---------------------------------------------------------------- 확인

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolState {
    pub program: Option<PathBuf>,
    pub version: Option<String>,
    /// 알 수 없으면 None.
    pub login: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct States {
    pub tools: HashMap<ToolId, ToolState>,
    pub herdr: Option<String>,
    pub git: Option<String>,
}

/// 모델이 도구와 맞는지.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fit {
    Works,
    /// 말은 하지만 파일을 읽거나 명령을 실행하지 못함.
    NoTools,
    /// 이 도구가 말을 거는 방식을 서버가 모름.
    NoDoor,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelState {
    /// 서버에 있는 모델. 이어지지 않았으면 그 까닭.
    pub names: Result<Vec<String>, String>,
    pub claude: Fit,
    pub codex: Fit,
}

/// 프로그램과 서버에 물어보는 일. 시험에서 바꿔 끼움.
#[async_trait::async_trait]
pub trait Probe: Send + Sync {
    fn find(&self, program: &str) -> Option<PathBuf>;
    /// 프로그램이 한 말. 실행하지 못했으면 None.
    async fn run(&self, program: &Path, args: &[&str]) -> Option<String>;
    /// `body`가 있으면 POST.
    async fn ask(&self, url: &str, body: Option<Value>) -> Result<(u16, String), String>;
    /// 프로그램을 켜 두고 한 줄씩 말을 주고받음. 할 말이 끝나거나 프로그램이 끝나면 돌아옴.
    /// `without`는 넘기지 않을 환경 변수. `at`은 일하는 폴더로, 없으면 아무 설정도 없는 곳.
    async fn talk(
        &self,
        program: &Path,
        args: &[&str],
        without: &[&str],
        at: Option<&Path>,
        talk: &mut dyn Talk,
    );
}

pub async fn check(p: &dyn Probe, tools: &Tools) -> States {
    let one = |tool: ToolId| async move {
        let program = tools.command(&tool).into_iter().next();
        let program = program.and_then(|c| p.find(&c));
        let Some(program) = program else {
            return (tool, ToolState::default());
        };
        let (version, login) = match tool {
            ToolId::Claude => tokio::join!(p.run(&program, &["--version"]), async {
                let said = p.run(&program, &["auth", "status"]).await?;
                // 이메일과 조직 이름도 섞여 옴. 이 칸만 읽음
                let v: Value = serde_json::from_str(&said).ok()?;
                v["loggedIn"].as_bool()
            }),
            ToolId::Codex => tokio::join!(p.run(&program, &["--version"]), async {
                let said = p.run(&program, &["login", "status"]).await?;
                match () {
                    () if said.contains("Not logged in") => Some(false),
                    () if said.contains("Logged in") => Some(true),
                    () => None,
                }
            }),
            // 어떤 인자를 받는지 모르므로 실행해 보지 않음
            ToolId::Own(_) => (None, None),
        };
        let state = ToolState {
            program: Some(program),
            version: version.as_deref().and_then(number),
            login,
        };
        (tool, state)
    };
    let ask = |name: &'static str| async move {
        let said = p.run(&p.find(name)?, &["--version"]).await?;
        number(&said)
    };
    let own: Vec<_> = tools
        .own
        .iter()
        .map(|o| ToolId::Own(o.id.clone()))
        .collect();
    let (claude, codex, herdr, git) = tokio::join!(
        one(ToolId::Claude),
        one(ToolId::Codex),
        ask("hc"),
        ask("git")
    );
    let mut all = HashMap::from([claude, codex]);
    for id in own {
        all.extend([one(id).await]);
    }
    States {
        tools: all,
        herdr,
        git,
    }
}

/// 숫자로 시작하는 첫 낱말.
fn number(said: &str) -> Option<String> {
    let starts = |w: &&str| w.starts_with(|c: char| c.is_ascii_digit());
    said.split_whitespace().find(starts).map(Into::into)
}

/// 도구가 하는 것처럼 도구 목록을 붙여 짧게 말을 걸어 봄.
pub async fn check_model(p: &dyn Probe, m: &LocalModel) -> ModelState {
    let names = p.ask(&format!("{}/v1/models", m.address), None).await;
    let names = names.map(|(_, text)| {
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        let all = v["data"].as_array().into_iter().flatten();
        all.filter_map(|m| Some(m["id"].as_str()?.to_string()))
            .collect()
    });
    if let Err(why) = &names {
        let failed = Fit::Failed(why.clone());
        return ModelState {
            names: Err(why.clone()),
            claude: failed.clone(),
            codex: failed,
        };
    }
    let schema = json!({"type": "object", "properties": {}});
    let messages = json!({
        "model": m.model, "max_tokens": 16,
        "messages": [{"role": "user", "content": "hi"}],
        "tools": [{"name": "look", "description": "look", "input_schema": schema}],
    });
    let responses = json!({
        "model": m.model, "max_output_tokens": 16, "input": "hi",
        "tools": [{"type": "function", "name": "look", "description": "look", "parameters": schema}],
    });
    // 큰 모델을 한꺼번에 두 번 부르지 않게 차례로 함
    ModelState {
        names,
        claude: fit(p
            .ask(&format!("{}/v1/messages", m.address), Some(messages))
            .await),
        codex: fit(p
            .ask(&format!("{}/v1/responses", m.address), Some(responses))
            .await),
    }
}

fn fit(said: Result<(u16, String), String>) -> Fit {
    let (code, text) = match said {
        Ok(s) => s,
        Err(why) => return Fit::Failed(why),
    };
    let v: Value = serde_json::from_str(&text).unwrap_or_default();
    let why = v["error"]["message"].as_str().or(v["error"].as_str());
    match code {
        200..300 => Fit::Works,
        // 모델을 못 찾아도 404임. 그때는 까닭이 적혀 옴
        404 | 405 if why.is_none() => Fit::NoDoor,
        _ if why.is_some_and(|w| w.contains("support tools")) => Fit::NoTools,
        _ => {
            let why = why.map_or(format!("서버가 {code}로 답했어요"), Into::into);
            Fit::Failed(why.chars().take(160).collect())
        }
    }
}

/// 직원은 사용자에게 저장된 환경 변수로도 일함. 앱이 받은 것과 다를 수 있음.
/// 값은 상태 확인 명령에만 넘기고 보이거나 저장하지 않음.
/// 앱을 켠 뒤에 설치하거나 로그인한 것도 여기서 보임.
fn saved_env(name: &str) -> Option<String> {
    let user = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Environment");
    user.ok()?.get_value(name).ok()
}

fn saved_path() -> Vec<PathBuf> {
    const PC: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
    let pc = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(PC);
    let pc = pc.ok().and_then(|k| k.get_value::<String, _>("Path").ok());
    let all = [pc, saved_env("Path")].into_iter().flatten();
    let known = |n: &str| std::env::var(n).ok();
    all.flat_map(|p| std::env::split_paths(&fill_in(&p, known)).collect::<Vec<_>>())
        .collect()
}

/// `%이름%`을 값으로 바꿈. 모르는 이름은 그대로 둠.
fn fill_in(text: &str, known: impl Fn(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('%') {
        out += &rest[..at];
        rest = &rest[at + 1..];
        let value = rest
            .find('%')
            .and_then(|end| Some((known(&rest[..end])?, end)));
        match value {
            Some((v, end)) => {
                out += &v;
                rest = &rest[end + 1..];
            }
            None => out.push('%'),
        }
    }
    out + rest
}

/// 앱에는 없고 사용자에게 저장된 로그인과 설정.
fn missing_env(
    has: impl Fn(&str) -> bool,
    saved: impl Fn(&str) -> Option<String>,
) -> impl Iterator<Item = (&'static str, String)> {
    const NAMES: [&str; 6] = [
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CONFIG_DIR",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_BASE_URL",
        "CODEX_HOME",
        "OPENAI_API_KEY",
    ];
    let new = NAMES.into_iter().filter(move |n| !has(n));
    new.filter_map(move |n| Some((n, saved(n)?)))
}

/// 직원과 같은 환경에서 창 없이 돌림. 버리면 프로그램도 끝남.
fn command(program: &Path, args: &[&str]) -> tokio::process::Command {
    let mut run = tokio::process::Command::new(program);
    for name in crate::herdr::outer_claude_here() {
        run.env_remove(name);
    }
    run.envs(missing_env(|n| std::env::var_os(n).is_some(), saved_env));
    run.args(args)
        .creation_flags(crate::herdr::CREATE_NO_WINDOW)
        .kill_on_drop(true);
    run
}

/// 프로그램이 스스로 끝날 때까지 줄을 주고받음.
async fn converse(mut child: tokio::process::Child, talk: &mut dyn Talk) -> std::io::Result<()> {
    let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
        return Ok(());
    };
    let mut from = BufReader::new(from).lines();
    let mut say = talk.open();
    loop {
        for line in say.drain(..) {
            to.write_all(format!("{line}\n").as_bytes()).await?;
        }
        to.flush().await?;
        if talk.is_done() {
            break;
        }
        let Some(line) = from.next_line().await? else {
            break;
        };
        say = talk.hear(&line);
    }
    // 말이 끝난 것을 알려 스스로 끝나게 함. 나머지 말은 버림
    drop(to);
    while from.next_line().await?.is_some() {}
    child.wait().await.map(|_| ())
}

/// 이 컴퓨터.
pub struct ThisPc;

const RUN_LIMIT: Duration = Duration::from_secs(20);
/// 한도는 도구가 서버에 물어보느라 10초 가까이 걸리기도 함.
const TALK_LIMIT: Duration = Duration::from_secs(60);
/// 큰 모델은 처음 부를 때 메모리에 올리느라 오래 걸림.
const ASK_LIMIT: Duration = Duration::from_secs(180);

#[async_trait::async_trait]
impl Probe for ThisPc {
    fn find(&self, program: &str) -> Option<PathBuf> {
        if program == "hc" {
            return crate::herdr::find_hc();
        }
        let ends = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT".into());
        let name = Path::new(program);
        let files = |dir: &Path| -> Option<PathBuf> {
            let whole = dir.join(name);
            if name.extension().is_some() && whole.is_file() {
                return Some(whole);
            }
            let named = |end: &str| PathBuf::from(format!("{}{end}", whole.display()));
            ends.split(';').map(named).find(|f| f.is_file())
        };
        if name.is_absolute() {
            return files(Path::new(""));
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        let dirs = std::env::split_paths(&path).chain(saved_path());
        dirs.into_iter().find_map(|d| files(&d))
    }

    async fn run(&self, program: &Path, args: &[&str]) -> Option<String> {
        let run = command(program, args).stdin(Stdio::null()).output();
        let out = tokio::time::timeout(RUN_LIMIT, run).await.ok()?.ok()?;
        // 로그인 여부를 오류 쪽에 적는 도구가 있음
        let said = [out.stdout, out.stderr].concat();
        Some(String::from_utf8_lossy(&said).into())
    }

    async fn talk(
        &self,
        program: &Path,
        args: &[&str],
        without: &[&str],
        at: Option<&Path>,
        talk: &mut dyn Talk,
    ) {
        let mut run = command(program, args);
        without.iter().for_each(|n| {
            run.env_remove(n);
        });
        // 정하지 않았으면 회사 폴더의 설정이 섞이지 않게 함
        let child = run
            .current_dir(at.map_or_else(std::env::temp_dir, Into::into))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(child) = child {
            let _ = tokio::time::timeout(TALK_LIMIT, converse(child, talk)).await;
        }
    }

    async fn ask(&self, url: &str, body: Option<Value>) -> Result<(u16, String), String> {
        let line = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(ASK_LIMIT)
            .build()
            .map_err(|e| e.to_string())?;
        let q = match body {
            Some(b) => line
                .post(url)
                .header("content-type", "application/json")
                .body(b.to_string()),
            None => line.get(url),
        };
        let r = q.send().await.map_err(|e| match () {
            () if e.is_connect() => "이 주소에 연결하지 못했어요".to_string(),
            () if e.is_timeout() => "서버가 제때 답하지 않았어요".into(),
            () => "서버의 답을 읽지 못했어요".into(),
        })?;
        let code = r.status().as_u16();
        let text = r.text().await.map_err(|_| "서버의 답을 읽지 못했어요")?;
        Ok((code, text))
    }
}

#[cfg(test)]
mod tests;
