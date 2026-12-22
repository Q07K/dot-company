//! 채팅에서 `/`로 쓰는 도구의 명령.
//!
//! 도구에 물으면 화면에서만 쓰는 명령(`/resume` 등)이 빠져서 옴.
//! 그래서 기본 명령은 앱이 알고, 직접 만든 명령과 스킬은 회사 폴더에서 도구에 물어 더함.

use crate::{
    account::{CodexTalk, Talk, claude_hello, list, text},
    tools::{Probe, ToolId, Tools},
};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Command {
    /// 입력 칸에 넣는 글. `/compact`, `$my-skill`.
    pub name: String,
    pub about: String,
    /// 뒤에 붙일 수 있는 말.
    pub hint: String,
    /// 같은 일을 하는 다른 이름.
    pub aliases: Vec<String>,
    /// 도구에 원래 있는 것이 아니라 사용자나 플러그인이 더한 것.
    pub mine: bool,
    /// 결과나 고를 것이 채팅으로 오지 않고 도구 화면에 나옴.
    pub screen: bool,
}

impl Command {
    /// 이름이나 다른 이름이 이 낱말인지.
    pub fn is(&self, word: &str) -> bool {
        self.name == word || self.aliases.iter().any(|a| a == word)
    }
}

/// 글의 첫 낱말이 가리키는 명령.
pub fn named<'a>(all: &'a [Command], said: &str) -> Option<&'a Command> {
    let word = said.split_whitespace().next()?;
    all.iter().find(|c| c.is(word))
}

/// 치던 글에 맞는 명령. 이름이 맞는 것이 먼저, 설명만 맞는 것이 나중.
pub fn matching<'a>(all: &'a [Command], typed: &str) -> Vec<&'a Command> {
    let word = typed.trim_start_matches('/').to_lowercase();
    let rank = |c: &Command| {
        let names = || {
            let all = std::iter::once(&c.name).chain(&c.aliases);
            all.map(|n| n[1..].to_lowercase())
        };
        match () {
            () if names().any(|n| n == word) => Some(0),
            () if names().any(|n| n.starts_with(&word)) => Some(1),
            // 플러그인의 명령은 `플러그인:명령`
            () if names().any(|n| n.split(':').any(|p| p.starts_with(&word))) => Some(2),
            () if names().any(|n| n.contains(&word)) => Some(3),
            () if c.about.to_lowercase().contains(&word) => Some(4),
            () => None,
        }
    };
    let mut found: Vec<_> = all.iter().filter_map(|c| Some((rank(c)?, c))).collect();
    found.sort_by_key(|(r, _)| *r);
    found.into_iter().map(|(_, c)| c).collect()
}

/// 묻지 않아도 아는 명령. 자주 쓰는 것부터.
pub fn known(tool: &ToolId) -> Vec<Command> {
    let table = match tool {
        ToolId::Claude => CLAUDE,
        ToolId::Codex => CODEX,
        ToolId::Own(_) => return vec![],
    };
    let one = |(names, about, shows): &(&str, &str, Shows)| {
        let mut names = names.split(' ').map(|n| format!("/{n}"));
        Command {
            name: names.next().unwrap_or_default(),
            about: about.to_string(),
            aliases: names.collect(),
            screen: *shows == Shows::Screen,
            ..Command::default()
        }
    };
    table.iter().map(one).collect()
}

/// 회사 폴더에서 쓸 수 있는 것을 도구에 물어 아는 것과 합침. 답이 없으면 None.
///
/// 폴더의 설정을 읽게 되므로, 사람이 그 폴더를 믿는다고 답한 뒤에만 불러야 함.
pub async fn read(p: &dyn Probe, tools: &Tools, tool: &ToolId, at: &Path) -> Option<Vec<Command>> {
    let program = p.find(tools.command(tool).first()?)?;
    let heard = match tool {
        ToolId::Claude => {
            let mut t = ClaudeList::default();
            p.talk(&program, &ASK_CLAUDE, &[], Some(at), &mut t).await;
            t.0
        }
        ToolId::Codex => {
            let mut t = CodexList::new(at);
            let args = ["app-server"];
            p.talk(&program, &args, &[], Some(at), &mut t).await;
            t.heard
        }
        ToolId::Own(_) => None,
    };
    Some(merge(known(tool), heard?))
}

fn merge(mut all: Vec<Command>, heard: Vec<Command>) -> Vec<Command> {
    let (mine, basic): (Vec<_>, Vec<_>) = heard.into_iter().partition(|c| c.mine);
    for new in basic {
        match all.iter_mut().find(|c| c.is(&new.name)) {
            Some(old) => old.hint = new.hint,
            None => all.push(new),
        }
    }
    for new in mine {
        // 같은 이름이면 직접 만든 것이 쓰임
        all.retain(|c| c.name != new.name);
        all.push(new);
    }
    all
}

/// 첫 줄만, 너무 길지 않게.
fn short(about: &str) -> String {
    let line = about.trim().lines().next().unwrap_or_default();
    line.chars().take(200).collect()
}

// ---------------------------------------------------------------- Claude Code

/// 직접 만든 명령까지 듣되, 훅과 MCP 서버는 켜지 않고 대화도 남기지 않음.
const ASK_CLAUDE: [&str; 10] = [
    "-p",
    "--input-format=stream-json",
    "--output-format=stream-json",
    "--verbose",
    "--no-session-persistence",
    "--strict-mcp-config",
    "--settings",
    r#"{"disableAllHooks":true}"#,
    "--tools",
    "",
];

/// 첫인사만 함. 모델을 부르지 않음.
#[derive(Default)]
struct ClaudeList(Option<Vec<Command>>);

impl Talk for ClaudeList {
    fn open(&mut self) -> Vec<String> {
        vec![claude_hello()]
    }

    fn hear(&mut self, line: &str) -> Vec<String> {
        let v: Value = serde_json::from_str(line).unwrap_or_default();
        if v["type"] == "control_response" {
            let all = list(&v["response"]["response"]["commands"]);
            self.0 = Some(all.filter_map(claude_command).collect());
        }
        vec![]
    }

    fn is_done(&self) -> bool {
        self.0.is_some()
    }
}

fn claude_command(v: &Value) -> Option<Command> {
    let name = text(&v["name"])?;
    let about = short(v["description"].as_str().unwrap_or_default());
    // 없어졌거나 이름이 바뀐 것, 도구가 스스로 쓰는 것
    let gone = ["(removed)", "Renamed to "];
    let inner = name.starts_with("__") || about.contains("sessions only)");
    if inner || gone.iter().any(|g| about.starts_with(g)) {
        return None;
    }
    let mine = v["builtin"] != true;
    let ends = [" (user)", " (project)"];
    let end = ends.iter().find_map(|e| about.strip_suffix(e));
    Some(Command {
        name: format!("/{name}"),
        about: end.unwrap_or(&about).into(),
        hint: short(v["argumentHint"].as_str().unwrap_or_default()),
        aliases: list(&v["aliases"])
            .filter_map(text)
            .map(|a| format!("/{a}"))
            .collect(),
        mine,
        screen: !mine,
    })
}

// ---------------------------------------------------------------- Codex

const SKILLS: u64 = 2;

struct CodexList {
    at: String,
    heard: Option<Vec<Command>>,
}

impl CodexList {
    fn new(at: &Path) -> Self {
        Self {
            at: at.display().to_string(),
            heard: None,
        }
    }
}

impl Talk for CodexList {
    fn open(&mut self) -> Vec<String> {
        let mut say = CodexTalk::hello();
        let ask = json!({"id": SKILLS, "method": "skills/list", "params": {"cwds": [self.at]}});
        say.push(ask.to_string());
        say
    }

    fn hear(&mut self, line: &str) -> Vec<String> {
        let v: Value = serde_json::from_str(line).unwrap_or_default();
        if v["id"] == SKILLS {
            let all = list(&v["result"]["data"]).flat_map(|d| list(&d["skills"]));
            self.heard = Some(all.filter_map(codex_skill).collect());
        }
        vec![]
    }

    fn is_done(&self) -> bool {
        self.heard.is_some()
    }
}

/// Codex의 스킬은 `/`가 아니라 `$`로 부름.
fn codex_skill(v: &Value) -> Option<Command> {
    if v["enabled"] == false {
        return None;
    }
    let about = text(&v["shortDescription"]).or_else(|| text(&v["description"]));
    Some(Command {
        name: format!("${}", text(&v["name"])?),
        about: short(&about.unwrap_or_default()),
        mine: true,
        ..Command::default()
    })
}

// ---------------------------------------------------------------- 기본 명령

#[derive(Clone, Copy, PartialEq)]
enum Shows {
    /// 직원이 일을 시작하거나 조용히 끝남.
    Chat,
    /// 고를 것이나 결과가 도구 화면에 나옴.
    Screen,
}
use Shows::{Chat, Screen};

/// 이름과 다른 이름, 하는 일, 나오는 곳. Claude Code 2.1.318에 있는 것을 확인함.
const CLAUDE: &[(&str, &str, Shows)] = &[
    ("model", "모델 바꾸기", Screen),
    ("compact", "긴 대화를 줄여서 이어 가기", Chat),
    ("clear reset new", "새 대화 시작", Chat),
    ("resume continue", "지난 대화 다시 열기", Screen),
    ("context", "대화가 얼마나 찼는지 보기", Screen),
    ("usage cost stats", "쓴 비용과 사용 한도 보기", Screen),
    ("effort", "사고 수준 바꾸기", Screen),
    ("plan", "고치기 전에 계획부터 세우기", Screen),
    (
        "rewind checkpoint undo",
        "대화나 코드를 전으로 되돌리기",
        Screen,
    ),
    (
        "permissions allowed-tools",
        "묻지 않고 허용할 일 정하기",
        Screen,
    ),
    ("status", "버전, 모델, 계정 상태 보기", Screen),
    ("diff", "바뀐 내용 보기", Screen),
    ("init", "프로젝트 설명 파일(CLAUDE.md) 만들기", Chat),
    ("code-review review", "바뀐 코드에서 문제 찾기", Chat),
    ("security-review", "바뀐 코드의 보안 살펴보기", Chat),
    ("simplify", "바뀐 코드를 더 단순하게 다듬기", Chat),
    ("verify", "바꾼 것이 정말 되는지 실행해 보기", Chat),
    ("run", "프로젝트의 앱을 켜서 확인하기", Chat),
    ("deep-research", "여러 자료를 찾아 보고서 쓰기", Chat),
    ("batch", "큰 일을 나눠 한꺼번에 하기", Chat),
    ("loop proactive", "정한 간격으로 되풀이하기", Chat),
    ("schedule routines", "클라우드에서 정한 때에 일하기", Chat),
    ("goal", "목표를 이룰 때까지 계속 일하기", Screen),
    ("btw", "하던 일을 두고 짧게 묻기", Screen),
    ("memory", "기억해 둔 지침 고치기", Screen),
    ("mcp", "연결한 외부 도구 보기", Screen),
    ("skills", "쓸 수 있는 스킬 보기", Screen),
    ("plugin plugins marketplace", "플러그인 관리하기", Screen),
    ("hooks", "걸어 둔 훅 보기", Screen),
    ("config settings", "도구 설정 바꾸기", Screen),
    ("output-style", "말하는 방식 바꾸기", Screen),
    ("fast", "빠른 모드 켜고 끄기", Screen),
    ("advisor", "더 좋은 모델에게 조언받기", Screen),
    ("autocompact", "대화를 저절로 줄이는 때 정하기", Screen),
    ("tasks bashes", "뒤에서 도는 일 보기", Screen),
    ("workflows", "작업 흐름의 진행 보기", Screen),
    ("list-agents peers", "말을 걸 수 있는 에이전트 보기", Screen),
    ("branch", "대화를 갈라 다른 방향 해 보기", Screen),
    ("fork", "대화를 복사해 뒤에서 일하기", Screen),
    ("subtask", "대화를 이어받은 도우미에게 맡기기", Screen),
    ("rename name", "대화 이름 바꾸기", Screen),
    ("recap", "지금까지를 한 줄로 정리하기", Screen),
    ("export", "대화를 파일로 내보내기", Screen),
    ("copy", "마지막 답을 복사하기", Screen),
    ("add-dir", "일할 수 있는 폴더 더하기", Screen),
    ("cd", "일하는 폴더 옮기기", Screen),
    ("artifacts", "만들어 올린 페이지 보기", Screen),
    ("insights", "그동안 쓴 방식 돌아보기", Screen),
    ("team-onboarding", "팀에 나눌 사용 안내 만들기", Chat),
    ("doctor checkup", "도구 설치 상태 점검하기", Chat),
    ("debug", "기록을 켜고 문제 찾기", Chat),
    ("skill-doctor", "안 쓰는 스킬 찾기", Screen),
    (
        "fewer-permission-prompts",
        "자주 묻는 읽기 허락 줄이기",
        Chat,
    ),
    ("update-config", "설정 파일을 말로 고치기", Chat),
    ("statusline", "도구 화면의 상태 줄 꾸미기", Chat),
    ("dataviz", "도표와 그래프를 보기 좋게 만들기", Chat),
    ("claude-api", "Claude API를 쓰는 코드 짜기", Chat),
    (
        "run-skill-generator",
        "앱을 켜는 법을 스킬로 적어 두기",
        Chat,
    ),
    (
        "plugin-authoring",
        "도구의 화면과 동작을 바꾸는 플러그인 만들기",
        Chat,
    ),
    ("workflow-authoring", "작업 흐름 쓰는 법 불러오기", Chat),
    ("design-sync", "화면 부품을 Claude 디자인에 올리기", Chat),
    ("design", "디자인 프로젝트에 접근하게 할지 정하기", Screen),
    ("design-consent", "디자인 프로젝트에 접근하게 하기", Screen),
    (
        "design-revoke",
        "디자인 프로젝트에 접근하지 못하게 하기",
        Screen,
    ),
    (
        "auto-mode-setup",
        "알아서 하는 모드에 내 환경 알려 주기",
        Screen,
    ),
    ("heapdump", "도구의 메모리를 파일로 남기기", Screen),
    ("import", "다른 도구의 설정 가져오기", Screen),
    ("reload-plugins", "바뀐 플러그인 다시 읽기", Screen),
    ("reload-skills", "바뀐 스킬 다시 읽기", Screen),
    ("theme", "도구 화면의 색 바꾸기", Screen),
    ("color", "도구 입력 줄의 색 바꾸기", Screen),
    ("focus", "도구 화면을 간단히 보기", Screen),
    ("tui", "도구 화면을 그리는 방식 바꾸기", Screen),
    ("scroll-speed", "도구 화면의 스크롤 빠르기", Screen),
    ("keybindings", "단축키 파일 열기", Screen),
    ("terminal-setup", "터미널에 줄바꿈 키 더하기", Screen),
    ("ide", "편집기와 연결하기", Screen),
    ("chrome", "크롬 연결 설정", Screen),
    ("sandbox", "명령을 가둬서 실행하기", Screen),
    ("voice", "말로 입력하기", Screen),
    ("remote-control rc", "다른 기기에서 이어서 보기", Screen),
    ("remote-env", "클라우드에서 쓸 환경 고르기", Screen),
    ("desktop app", "데스크톱 앱에서 이어 하기", Screen),
    ("mobile ios android", "휴대폰 앱 받는 QR 보기", Screen),
    ("teleport tp", "클라우드의 대화 가져오기", Screen),
    ("web-setup", "클라우드 작업에 GitHub 연결하기", Screen),
    ("install-github-app", "GitHub에 Claude 연결하기", Screen),
    ("install-slack-app", "Slack에 Claude 연결하기", Screen),
    ("usage-credits", "한도를 넘었을 때 쓸 금액 정하기", Screen),
    ("upgrade", "요금제 올리는 페이지 열기", Screen),
    ("privacy-settings", "개인정보 설정 보기", Screen),
    ("login", "로그인하기", Screen),
    (
        "logout",
        "로그아웃. 이 컴퓨터의 직원 모두에게 해당함",
        Screen,
    ),
    ("feedback", "만든 회사에 의견 보내기", Screen),
    ("bug share", "만든 회사에 문제 알리기", Screen),
    ("release-notes", "새로 바뀐 것 보기", Screen),
    ("powerup", "기능을 짧게 배워 보기", Screen),
    ("help", "도움말 보기", Screen),
    ("background bg", "대화를 뒤로 보내고 도구 끝내기", Screen),
    ("stop", "뒤로 보낸 대화 멈추기", Screen),
    ("exit quit", "도구 끝내기. 직원이 퇴근함", Screen),
];

/// Codex 0.170.0 기준. 공식 문서에서 옮김.
const CODEX: &[(&str, &str, Shows)] = &[
    ("model", "모델과 사고 수준 바꾸기", Screen),
    ("compact", "긴 대화를 줄여서 이어 가기", Chat),
    ("clear", "화면을 비우고 새 대화 시작", Chat),
    ("new", "새 대화 시작", Screen),
    ("resume", "지난 대화 다시 열기", Screen),
    ("status", "설정과 쓴 토큰 보기", Screen),
    ("usage", "사용량 보기", Screen),
    ("permissions", "묻지 않고 할 수 있는 일 정하기", Screen),
    ("review", "바뀐 코드에서 문제 찾기", Screen),
    ("diff", "바뀐 내용 보기", Screen),
    ("plan", "고치기 전에 계획부터 세우기", Screen),
    ("goal", "오래 걸리는 일의 목표 정하기", Screen),
    ("init", "프로젝트 설명 파일(AGENTS.md) 만들기", Chat),
    ("skills", "쓸 수 있는 스킬 보기", Screen),
    ("mcp", "연결한 외부 도구 보기", Screen),
    ("plugins", "플러그인 보기", Screen),
    ("apps", "연결한 앱 보기", Screen),
    ("hooks", "걸어 둔 훅 보기", Screen),
    ("memories", "기억 기능 정하기", Screen),
    ("config", "도구 설정 바꾸기", Screen),
    ("fast", "빠른 모드 켜고 끄기", Screen),
    ("side btw", "하던 일을 두고 짧게 묻기", Screen),
    ("agents", "에이전트 모아 보기", Screen),
    ("subagents", "도우미 에이전트로 옮겨 보기", Screen),
    ("fork", "대화를 복사해 새로 시작", Screen),
    ("rename", "대화 이름 바꾸기", Screen),
    ("recap", "지금까지를 정리하기", Screen),
    ("export", "대화를 파일로 내보내기", Screen),
    ("copy", "마지막 답을 복사하기", Screen),
    ("mention", "파일 붙이기", Screen),
    ("presets", "자주 쓰는 말 저장하고 쓰기", Screen),
    ("ps", "뒤에서 도는 명령 보기", Screen),
    ("stop", "뒤에서 도는 명령 멈추기", Screen),
    ("approve", "저절로 거절된 일을 다시 해 보기", Screen),
    ("cd", "일하는 폴더 옮기기", Screen),
    ("pwd", "일하는 폴더 보기", Screen),
    ("worktree", "작업 폴더를 따로 나눠 일하기", Screen),
    ("experimental", "시험 중인 기능 켜고 끄기", Screen),
    ("import", "다른 도구의 설정 가져오기", Screen),
    ("ide", "편집기에서 보던 것 전하기", Screen),
    ("app", "데스크톱 앱에서 이어 하기", Screen),
    (
        "setup-default-sandbox",
        "명령을 가둬서 실행하도록 준비",
        Screen,
    ),
    ("theme", "도구 화면의 색 바꾸기", Screen),
    ("statusline", "도구 화면의 상태 줄 꾸미기", Screen),
    ("title", "터미널 제목 꾸미기", Screen),
    ("pets", "도구 화면의 동물 고르기", Screen),
    ("keymap", "단축키 바꾸기", Screen),
    ("vim", "Vim 방식으로 입력하기", Screen),
    ("raw", "꾸미지 않은 글로 보기", Screen),
    ("tui", "도구 화면을 그리는 방식 바꾸기", Screen),
    ("voice", "말로 이야기하기", Screen),
    ("daemon", "뒤에서 도는 서버 관리", Screen),
    ("warnings", "쌓인 경고 보기", Screen),
    ("debug-config", "설정이 어디서 왔는지 보기", Screen),
    ("feedback", "만든 회사에 의견 보내기", Screen),
    ("archive", "대화를 보관하고 끝내기", Screen),
    ("delete", "대화를 아주 지우기", Screen),
    (
        "logout",
        "로그아웃. 이 컴퓨터의 직원 모두에게 해당함",
        Screen,
    ),
    ("exit quit", "도구 끝내기. 직원이 퇴근함", Screen),
];

#[cfg(test)]
mod tests;
