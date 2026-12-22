---
type: issue
status: 해결
created: 2026-12-22
related: [shared/design/meeting.md, shared/design/employee-chat.md]
tags: [Claude Code]
---

# 긴 말이 `<pasted_content>`로 감싸여 와서 회의 차례를 알아보지 못함

## 겪은 일

- 진짜 직원으로 회의를 시험함. 차례가 끝난 직원이 "다 했어요"로 남아 나를 기다리는 일로 셈
- 회의 차례 글이 채팅에 감싸는 글까지 그대로 보임

## 원인

- 앱이 보낸 긴 글을 Claude Code가 붙여 넣은 글로 봄. `UserPromptSubmit` 훅에 `<pasted_content id="…">`로 감싼 글이 옴
- 앱은 글의 첫머리로 회의 차례인지 구분함

## 해결

- 글 전체가 감싸였을 때만 벗김(`claude.rs`의 `unpasted`)
- 진짜 회의를 다시 해서 확인함

## 다시 안 나게

- 시험: `pasted_prompt_loses_its_wrapping`
- 직원에게 보내는 글의 모양을 바꾸면 가짜 시험만 믿지 않고 진짜 직원으로 한 번 해 봄
