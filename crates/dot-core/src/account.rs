//! 도구의 계정: 고를 수 있는 모델과 사용 한도.
//!
//! 도구가 공식으로 여는 말로만 물어봄. 로그인 토큰을 읽지 않고, 모델을 부르지 않아 사용량도 쓰지 않음.
//! 답에 이메일과 조직 이름이 섞여 오므로 필요한 칸만 읽음.

use crate::tools::{Probe, ToolId, Tools};
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::SystemTime};

/// 도구가 알려 준 모델 하나.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolModel {
    /// 도구에 넘기는 이름.
    pub name: String,
    /// 화면에 보일 이름.
    pub label: String,
    /// 줄인 이름이 가리키는 진짜 이름.
    pub full: Option<String>,
    /// 이 모델이 받는 사고 수준. 비었으면 고를 수 없음.
    pub efforts: Vec<String>,
}

/// 한 기간의 한도.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub name: String,
    /// 쓴 비율(%).
    pub used: u32,
    /// 다시 차는 때(1970년부터 센 초).
    pub resets: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Limits {
    Known(Vec<Window>),
    /// API 키나 다른 서비스로 일함. 요금제의 한도가 없음.
    NoPlan,
    LoggedOut,
    /// 알아내지 못한 까닭.
    Unknown(String),
}

/// 도구가 한 번 답한 것.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub models: Vec<ToolModel>,
    /// 고르지 않으면 쓰는 모델.
    pub now: Option<String>,
    pub limits: Limits,
    /// 직원이 쓰는 로그인이 아니라 이 컴퓨터에 로그인한 계정의 한도.
    pub by_login: bool,
}

impl Default for Answer {
    fn default() -> Self {
        Self {
            models: vec![],
            now: None,
            limits: Limits::Unknown("도구가 답하지 않았어요".into()),
            by_login: false,
        }
    }
}

/// 지금까지 아는 것. 파일에 저장하지 않음.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub models: Vec<ToolModel>,
    pub now: Option<String>,
    /// 마지막 답.
    pub limits: Limits,
    /// 마지막으로 물어본 때.
    pub asked: i64,
    /// 마지막으로 알아낸 한도와 그때.
    pub seen: Option<(Vec<Window>, i64)>,
    /// `seen`이 직원이 쓰는 로그인이 아니라 이 컴퓨터에 로그인한 계정의 것.
    pub by_login: bool,
}

impl Account {
    /// 이번에 알아내지 못한 것은 `old`에서 이어받음.
    pub fn new(a: Answer, asked: i64, old: Option<&Account>) -> Self {
        let seen = match &a.limits {
            Limits::Known(all) => Some((all.clone(), asked)),
            Limits::Unknown(_) => old.and_then(|o| o.seen.clone()),
            Limits::NoPlan | Limits::LoggedOut => None,
        };
        let by_login = match &a.limits {
            Limits::Known(_) => a.by_login,
            _ => seen.is_some() && old.is_some_and(|o| o.by_login),
        };
        let (mut models, mut now) = (a.models, a.now);
        if let Some(old) = old.filter(|_| models.is_empty()) {
            (models, now) = (old.models.clone(), old.now.clone());
        }
        Self {
            models,
            now,
            limits: a.limits,
            asked,
            seen,
            by_login,
        }
    }

    /// 이름이나 진짜 이름으로 찾음.
    pub fn model(&self, name: &str) -> Option<&ToolModel> {
        let full = |m: &&ToolModel| m.full.as_deref() == Some(name);
        let same = self.models.iter().find(|m| m.name == name);
        same.or_else(|| self.models.iter().find(full))
    }

    /// 고를 수 있는 사고 수준. 모델을 고르지 않았으면 도구가 쓰는 모델의 것. 모르면 비어 있음.
    pub fn efforts(&self, engine: Option<&str>) -> &[String] {
        let name = engine.or(self.now.as_deref());
        name.and_then(|n| self.model(n)).map_or(&[], |m| &m.efforts)
    }
}

/// 1970년부터 센 초.
pub fn now() -> i64 {
    let since = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default();
    since.as_secs() as i64
}

/// 도구에 물어봄. 물어볼 줄 모르는 도구면 None.
pub async fn read(p: &dyn Probe, tools: &Tools, tool: &ToolId) -> Option<Answer> {
    let program = p.find(tools.command(tool).first()?)?;
    Some(match tool {
        ToolId::Claude => {
            let mut t = ClaudeTalk::default();
            p.talk(&program, &CLAUDE, &[], None, &mut t).await;
            let by_token = t.by_token;
            let mut a = t.answer();
            if by_token && matches!(a.limits, Limits::Unknown(_)) {
                // 토큰으로는 한도를 말하지 않으므로, 이 컴퓨터에 로그인한 계정의 것을 물어봄
                let mut t = ClaudeTalk::default();
                p.talk(&program, &CLAUDE, &[TOKEN], None, &mut t).await;
                a.limits = t.answer().limits;
                a.by_login = matches!(a.limits, Limits::Known(_));
                if !a.by_login {
                    let why = format!("환경 변수 {TOKEN}으로 일하면 도구가 말하지 않아요");
                    a.limits = Limits::Unknown(why);
                }
            }
            a
        }
        ToolId::Codex => {
            let mut t = CodexTalk::default();
            let args = ["app-server"];
            p.talk(&program, &args, &[], None, &mut t).await;
            t.answer()
        }
        ToolId::Own(_) => return None,
    })
}

/// 프로그램과 한 줄씩 주고받는 말.
pub trait Talk: Send {
    fn open(&mut self) -> Vec<String>;
    /// 한 줄을 듣고 이어서 할 말.
    fn hear(&mut self, line: &str) -> Vec<String>;
    fn is_done(&self) -> bool;
}

pub(crate) fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(Into::into)
}

pub(crate) fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn percent(v: &Value) -> Option<u32> {
    v.as_f64().filter(|p| *p >= 0.0).map(|p| p.round() as u32)
}

fn known(all: Vec<Window>, who: &str) -> Limits {
    if all.is_empty() {
        return Limits::Unknown(format!("{who}가 한도를 알려 주지 않았어요"));
    }
    Limits::Known(all)
}

// ---------------------------------------------------------------- Claude Code

/// 사용자의 훅, 플러그인, MCP 서버를 켜지 않고, 대화를 남기지 않음.
pub(crate) const CLAUDE: [&str; 8] = [
    "-p",
    "--input-format=stream-json",
    "--output-format=stream-json",
    "--verbose",
    "--safe-mode",
    "--no-session-persistence",
    "--tools",
    "",
];

/// 이 환경 변수의 토큰은 로그인한 계정보다 먼저 쓰임.
const TOKEN: &str = "CLAUDE_CODE_OAUTH_TOKEN";

/// 첫인사의 답에서 모델과 로그인 방법을, `/usage`의 결과에서 한도를 읽음.
#[derive(Default)]
pub(crate) struct ClaudeTalk {
    answer: Answer,
    /// Anthropic의 계정으로 일함.
    first_party: bool,
    /// 환경 변수의 토큰으로 일함.
    by_token: bool,
    done: bool,
}

impl ClaudeTalk {
    pub fn answer(self) -> Answer {
        self.answer
    }

    fn end(&mut self, limits: Limits) -> Vec<String> {
        self.answer.limits = limits;
        self.done = true;
        vec![]
    }

    fn greeted(&mut self, v: &Value) -> Vec<String> {
        for m in list(&v["models"]) {
            let Some(name) = text(&m["value"]) else {
                continue;
            };
            let full = text(&m["resolvedModel"]);
            // 도구의 설정을 무시하는 것이라 "도구 설정대로"와 다름
            if name == "default" {
                self.answer.now = full;
                continue;
            }
            self.answer.models.push(ToolModel {
                label: text(&m["displayName"]).unwrap_or_else(|| name.clone()),
                name,
                full,
                efforts: list(&m["supportedEffortLevels"]).filter_map(text).collect(),
            });
        }
        let account = &v["account"];
        let used = |k: &str| text(&account[k]).filter(|s| s != "none");
        self.first_party = used("apiProvider").is_none_or(|p| p == "firstParty");
        if used("apiKeySource").is_some() || !self.first_party {
            return self.end(Limits::NoPlan);
        }
        if account["tokenSource"] == "none" {
            return self.end(Limits::LoggedOut);
        }
        self.by_token = account["tokenSource"] == TOKEN;
        // 명령으로 알아듣지 못하면 모델에게 하는 말이 되어 사용량을 씀
        let knows = |c: &Value| c["name"] == "usage" && c["builtin"] == true;
        if !list(&v["commands"]).any(knows) {
            let why = "이 버전의 Claude Code는 한도를 알려 주지 않아요";
            return self.end(Limits::Unknown(why.into()));
        }
        let say = json!({
            "type": "user", "session_id": "", "parent_tool_use_id": null,
            "message": {"role": "user", "content": "/usage"},
        });
        vec![say.to_string()]
    }
}

/// 이것만 보내면 모델을 부르지 않음.
pub(crate) fn claude_hello() -> String {
    let request = json!({"subtype": "initialize"});
    json!({"type": "control_request", "request_id": "1", "request": request}).to_string()
}

impl Talk for ClaudeTalk {
    fn open(&mut self) -> Vec<String> {
        vec![claude_hello()]
    }

    fn hear(&mut self, line: &str) -> Vec<String> {
        let v: Value = serde_json::from_str(line).unwrap_or_default();
        match v["type"].as_str() {
            Some("control_response") => return self.greeted(&v["response"]["response"]),
            Some("system") if v["subtype"] == "init" => {
                self.answer.now = text(&v["model"]).or(self.answer.now.take());
            }
            Some("result") => {
                self.done = true;
                if self.answer.limits == Answer::default().limits {
                    self.answer.limits = known(vec![], "Claude Code");
                }
            }
            _ => {
                if let Some(report) = v.get("usage_report") {
                    let all = list(&report["rate_limits"]["limits"]);
                    let all = all.filter_map(claude_window).collect();
                    self.answer.limits = known(all, "Claude Code");
                }
            }
        }
        vec![]
    }

    fn is_done(&self) -> bool {
        self.done
    }
}

fn claude_window(v: &Value) -> Option<Window> {
    let name = match (v["kind"].as_str()?, v["group"].as_str()) {
        ("session", _) => "5시간".to_string(),
        ("weekly_all", _) => "일주일".into(),
        (_, group) => {
            let of = text(&v["scope"]["model"]["display_name"]);
            let of = of.unwrap_or_else(|| "그 밖의 한도".into());
            match group {
                Some("weekly") => format!("일주일 · {of}"),
                _ => of,
            }
        }
    };
    Some(Window {
        name,
        used: percent(&v["percent"])?,
        resets: v["resets_at"].as_str().and_then(seconds),
    })
}

/// `2026-12-22T15:40:00+00:00`을 1970년부터 센 초로 바꿈.
fn seconds(time: &str) -> Option<i64> {
    let (date, clock) = time.split_once('T')?;
    let at = clock.find(['Z', '+', '-'])?;
    let (clock, zone) = clock.split_at(at);
    let numbers = |s: &str, by: char| -> Option<Vec<i64>> {
        s.split(by)
            .map(|n| n.parse::<u32>().ok().map(i64::from))
            .collect()
    };
    let [year, month, day] = numbers(date, '-')?[..] else {
        return None;
    };
    let [h, m, s] = numbers(clock.split('.').next()?, ':')?[..] else {
        return None;
    };
    let away = match zone.split_at(1) {
        ("Z", "") => 0,
        (sign, zone) => {
            let [h, m] = numbers(zone, ':')?[..] else {
                return None;
            };
            (h * 3600 + m * 60) * if sign == "-" { -1 } else { 1 }
        }
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || h > 23 || m > 59 || s > 60 {
        return None;
    }
    // 3월에서 시작하는 해로 세면 윤일이 늘 끝에 옴
    let (y, m0) = (year - i64::from(month < 3), (month + 9) % 12);
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m0 * 306 + 5) / 10 + day - 1 - 719_468;
    Some(days * 86_400 + h * 3600 + m * 60 + s - away)
}

// ---------------------------------------------------------------- Codex

const ACCOUNT: u64 = 2;
const LIMITS: u64 = 3;
const MODELS: u64 = 4;
const CONFIG: u64 = 5;

/// `codex app-server`에 네 가지를 한꺼번에 묻고 번호로 답을 가려 들음.
#[derive(Default)]
pub(crate) struct CodexTalk {
    heard: BTreeMap<u64, Value>,
}

impl CodexTalk {
    /// 다른 것을 묻기 전에 하는 인사. 번호 1을 씀.
    pub fn hello() -> Vec<String> {
        let me =
            json!({"name": "dot-company", "title": null, "version": env!("CARGO_PKG_VERSION")});
        let me = json!({"clientInfo": me, "capabilities": null});
        vec![
            json!({"id": 1, "method": "initialize", "params": me}).to_string(),
            json!({"method": "initialized"}).to_string(),
        ]
    }

    pub fn answer(self) -> Answer {
        let of = |id: u64| self.heard.get(&id).unwrap_or(&Value::Null);
        let shown = list(&of(MODELS)["data"]).filter(|m| m["hidden"] != true);
        let shown: Vec<_> = shown.collect();
        let basic = shown.iter().find(|m| m["isDefault"] == true);
        let now = text(&of(CONFIG)["config"]["model"]);
        let models = shown.iter().filter_map(|m| {
            let name = text(&m["model"])?;
            let efforts = list(&m["supportedReasoningEfforts"]);
            Some(ToolModel {
                label: text(&m["displayName"]).unwrap_or_else(|| name.clone()),
                name,
                full: None,
                efforts: efforts
                    .filter_map(|e| text(&e["reasoningEffort"]))
                    .collect(),
            })
        });
        Answer {
            now: now.or_else(|| text(&basic?["model"])),
            models: models.collect(),
            limits: self.limits(),
            by_login: false,
        }
    }

    fn limits(&self) -> Limits {
        let Some(a) = self.heard.get(&ACCOUNT).filter(|a| a.is_object()) else {
            return Answer::default().limits;
        };
        match a["account"]["type"].as_str() {
            Some("chatgpt") => {}
            None if a["requiresOpenaiAuth"] == true => return Limits::LoggedOut,
            _ => return Limits::NoPlan,
        }
        let Some(v) = self.heard.get(&LIMITS) else {
            return known(vec![], "Codex");
        };
        let main = &v["rateLimits"];
        let others = v["rateLimitsByLimitId"].as_object().into_iter().flatten();
        let others = others.filter(|(id, _)| main["limitId"] != id.as_str());
        let all = std::iter::once(main).chain(others.map(|(_, v)| v));
        let windows = all.flat_map(|one| {
            let of = text(&one["limitName"]);
            ["primary", "secondary"]
                .into_iter()
                .filter_map(move |k| codex_window(of.as_deref(), &one[k]))
        });
        known(windows.collect(), "Codex")
    }
}

impl Talk for CodexTalk {
    fn open(&mut self) -> Vec<String> {
        let ask = |id: u64, method: &str, params: Value| {
            json!({"id": id, "method": method, "params": params}).to_string()
        };
        let mut say = Self::hello();
        say.extend([
            ask(ACCOUNT, "account/read", json!({"refreshToken": false})),
            ask(
                LIMITS,
                "account/rateLimits/read",
                json!({"excludeResetCreditDetails": true}),
            ),
            ask(MODELS, "model/list", json!({"limit": 100})),
            ask(CONFIG, "config/read", json!({"includeLayers": false})),
        ]);
        say
    }

    fn hear(&mut self, line: &str) -> Vec<String> {
        let mut v: Value = serde_json::from_str(line).unwrap_or_default();
        // 거절당한 것은 Null로 남음
        if let Some(id) = v["id"].as_u64() {
            self.heard.insert(id, v["result"].take());
        }
        vec![]
    }

    fn is_done(&self) -> bool {
        [ACCOUNT, LIMITS, MODELS, CONFIG]
            .iter()
            .all(|id| self.heard.contains_key(id))
    }
}

fn codex_window(of: Option<&str>, v: &Value) -> Option<Window> {
    let time = match v["windowDurationMins"].as_i64() {
        Some(10_080) => "일주일".to_string(),
        Some(m) if m % 1440 == 0 => format!("{}일", m / 1440),
        Some(m) if m % 60 == 0 => format!("{}시간", m / 60),
        Some(m) => format!("{m}분"),
        None => "한도".into(),
    };
    Some(Window {
        name: of.map_or(time.clone(), |of| format!("{of} · {time}")),
        used: percent(&v["usedPercent"])?,
        resets: v["resetsAt"].as_i64(),
    })
}

#[cfg(test)]
pub(crate) mod tests;
