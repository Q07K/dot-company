---
type: issue
status: 해결
created: 2026-12-22
related: [shared/design/employee-chat.md, shared/design/herdr-core-api.md]
tags: [Claude Code, herdr]
---

# Claude Code 안에서 앱을 켜면 직원이 계속 "출근하는 중"으로 남음

## 겪은 일

- 직원이 대답까지 했는데 상태가 "출근하는 중"에서 바뀌지 않음
- 10초 뒤 필요 없는 도구 화면이 열림

## 원인

- 앱을 Claude Code가 실행함. `CLAUDECODE` 같은 환경 변수가 herdr-core를 거쳐 직원에게 넘어감
- 이 변수가 있으면 직원의 Claude Code가 상태를 알리지 않음. 변수를 빼자 3초 만에 "대기"로 바뀜

## 해결

- `CLAUDECODE`가 있을 때만 `CLAUDE`로 시작하는 변수를 빼고 세션을 켬
- 로그인(`CLAUDE_CODE_OAUTH_TOKEN`)과 설정 폴더(`CLAUDE_CONFIG_DIR`)는 넘김

## 다시 안 나게

- 시험: `outer_claude_session_is_not_passed_on`
- 이미 켜져 있던 세션에는 듣지 않음. 층의 문을 닫았다가 다시 열어야 함
