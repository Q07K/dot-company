---
type: decision
status: 확정
created: 2026-12-22
related: [shared/design/employee-chat.md, shared/decisions/runtime-herdr-core.md, shared/requirements/first-version.md]
tags: [채팅, 결재, 화면]
---

# 직원과는 채팅으로 일함

## 맥락

- 처음에는 직원을 누르면 터미널이 열리고, 결재도 터미널에서만 답하는 것으로 제안함
- 사용자가 터미널을 최대한 보지 않기를 원함

## 정한 것 (사용자, 2026-12-22)

- 직원을 누르면 바로 채팅이 열림. 보고서를 들고 온 직원만 채팅 대신 보고서가 열림(사용자 결정, 2026-12-22)
- 터미널은 최대한 보지 않음
- 채팅에서 내장 명령을 포함해 도구의 모든 명령을 씀
- 결재는 채팅의 허용, 거절 버튼으로 답함

## 지킬 것

- 버튼은 사람이 누름. 앱이 알아서 허용하지 않음
- 무엇을 바꾸려는지 보여 준 뒤에 버튼을 보임. 내용을 받지 못하면 버튼 대신 터미널을 보여 줌
- 버튼은 도구가 제공하는 결재 기능으로만 답함. 터미널에 키를 대신 넣지 않음. 질문 모양이 바뀌면 잘못 누를 수 있음

## 버린 것

- 결재를 터미널에서만 답하기: 결재할 때마다 터미널을 봐야 함

## 근거

- Claude Code로 시험함. 바꿀 내용이 담겨 오고, 앱이 돌려준 거절을 따름
- 앱이 꺼져도 같은 질문이 터미널에 남음
- 자세한 결과는 `shared/design/employee-chat.md`

## 감수할 것

- Codex에서는 아직 확인하지 못함
- 도구의 결재 기능이 바뀌면 앱도 고쳐야 함

## 반영

- 코드: 채팅, 결재, 도구 화면, `/` 명령 목록을 만듦(`chat_view.rs`, `command_list.rs`)
- 문서: `shared/design/employee-chat.md`, `shared/design/company-mapping.md`, `shared/requirements/first-version.md`
