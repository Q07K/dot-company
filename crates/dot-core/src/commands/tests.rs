use super::*;

fn names<'a>(all: impl IntoIterator<Item = &'a Command>) -> Vec<&'a str> {
    all.into_iter().map(|c| c.name.as_str()).collect()
}

fn claude(commands: Value) -> Vec<Command> {
    let mut t = ClaudeList::default();
    assert_eq!(t.open().len(), 1);
    t.hear(r#"{"type": "system"}"#);
    assert!(!t.is_done());
    let answer =
        json!({"type": "control_response", "response": {"response": {"commands": commands}}});
    // 이어서 할 말이 없어야 모델을 부르지 않음
    assert!(t.hear(&answer.to_string()).is_empty());
    assert!(t.is_done());
    merge(known(&ToolId::Claude), t.0.unwrap())
}

#[test]
fn own_commands_join_the_basic_ones() {
    let all = claude(json!([
        {"name": "compact", "description": "Free up context", "argumentHint": "<how>", "builtin": true},
        {"name": "brand-new", "description": "Something new", "builtin": true},
        {"name": "release-note", "description": "릴리스 노트를 씀 (project)", "argumentHint": "<version>"},
    ]));
    let compact = named(&all, "/compact").unwrap();
    // 아는 것은 우리말 설명을 두고, 뒤에 붙일 말만 도구에서 들음
    assert_eq!(compact.about, "긴 대화를 줄여서 이어 가기");
    assert_eq!(
        (&*compact.hint, compact.mine, compact.screen),
        ("<how>", false, false)
    );
    // 도구가 말해 주지 않는, 화면에서만 쓰는 명령도 있음
    assert!(named(&all, "/permissions").unwrap().screen);
    // 모르는 기본 명령은 어디에 답할지 몰라 화면을 엶
    let new = named(&all, "/brand-new").unwrap();
    assert_eq!(
        (&*new.about, new.mine, new.screen),
        ("Something new", false, true)
    );
    let own = named(&all, "/release-note 1.2").unwrap();
    assert_eq!((&*own.about, &*own.hint), ("릴리스 노트를 씀", "<version>"));
    assert_eq!((own.mine, own.screen), (true, false));
}

#[test]
fn own_command_wins_over_a_basic_one_of_the_same_name() {
    let all = claude(json!([{"name": "diff", "description": "내 것"}]));
    let same: Vec<_> = all.iter().filter(|c| c.name == "/diff").collect();
    assert_eq!(same.len(), 1);
    assert!(same[0].mine && !same[0].screen);
}

#[test]
fn removed_and_inner_commands_are_left_out() {
    let all = claude(json!([
        {"name": "agents", "description": "(removed) Ask Claude", "builtin": true},
        {"name": "extra-usage", "description": "Renamed to /usage-credits", "builtin": true},
        {"name": "__remote-workflow", "description": "Run", "builtin": true},
        {"name": "workflow-launch-exec", "description": "Run it (workflow_launch event sessions only)", "builtin": true},
        {"description": "이름 없음"},
    ]));
    assert_eq!(all, known(&ToolId::Claude));
}

#[test]
fn long_descriptions_are_cut_to_one_line() {
    let long = format!("첫 줄{}\n둘째 줄", "가".repeat(900));
    let all = claude(json!([{"name": "mine", "description": long}]));
    let about = &named(&all, "/mine").unwrap().about;
    assert_eq!(about.chars().count(), 200);
}

#[test]
fn codex_skills_are_called_with_a_dollar() {
    let mut t = CodexList::new(Path::new(r"C:\work"));
    assert!(t.open().last().unwrap().contains(r"C:\\work"));
    t.hear(r#"{"id": 1, "result": {}}"#);
    assert!(!t.is_done());
    let skills = json!([
        {"name": "pdf", "description": "PDF를 읽음", "enabled": true},
        {"name": "off", "description": "꺼 둔 것", "enabled": false},
    ]);
    t.hear(&json!({"id": 2, "result": {"data": [{"skills": skills}]}}).to_string());
    assert!(t.is_done());
    let all = merge(known(&ToolId::Codex), t.heard.unwrap());
    assert!(named(&all, "$pdf 읽어 줘").unwrap().mine);
    assert!(named(&all, "$off").is_none());
    // `/`로 찾아도 나옴
    assert_eq!(names(matching(&all, "/pdf")), ["$pdf"]);
}

#[test]
fn a_tool_that_refuses_the_question_still_ends_the_talk() {
    let mut t = CodexList::new(Path::new("a"));
    t.hear(r#"{"id": 2, "error": {"message": "unknown method"}}"#);
    assert!(t.is_done());
}

#[test]
fn matching_puts_names_before_descriptions() {
    let all = claude(json!([
        {"name": "siloroot:note", "description": "공부 노트"},
        {"name": "footnote", "description": "각주"},
    ]));
    assert_eq!(matching(&all, "/").len(), all.len());
    // 다 친 이름이 맨 앞
    assert_eq!(names(matching(&all, "/plan"))[0], "/plan");
    assert_eq!(names(matching(&all, "/comp"))[0], "/compact");
    // 다른 이름으로도 찾음
    assert_eq!(names(matching(&all, "/new"))[0], "/clear");
    let note = names(matching(&all, "/note"));
    assert_eq!(note[0], "/siloroot:note");
    assert!(note.contains(&"/footnote"));
    // 우리말로도 찾음
    assert!(names(matching(&all, "/모델")).contains(&"/model"));
    assert_eq!(names(matching(&all, "/MODEL"))[0], "/model");
    assert!(matching(&all, "/없는명령").is_empty());
}

#[test]
fn known_commands_have_no_doubles() {
    for tool in [ToolId::Claude, ToolId::Codex] {
        let all = known(&tool);
        let mut words: Vec<_> = all
            .iter()
            .flat_map(|c| std::iter::once(&c.name).chain(&c.aliases))
            .collect();
        let count = words.len();
        words.sort();
        words.dedup();
        assert_eq!(words.len(), count);
        assert!(all.iter().all(|c| !c.about.is_empty()));
    }
    assert!(known(&ToolId::Own("a".into())).is_empty());
}
