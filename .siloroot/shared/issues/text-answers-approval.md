---
type: issue
status: 해결
created: 2026-12-22
related: [shared/design/employee-chat.md, shared/design/approval-inbox.md]
tags: [Claude Code]
---

# 결재를 기다리는 직원에게 보낸 말이 결재의 답이 될 수 있음

## 겪은 일

- 전체 공지를 만들다가 찾음. 결재를 기다리는 직원에게도 글과 엔터가 바로 나감
- 실제 직원에게서 일어난 것은 아님. 시험으로 확인함

## 원인

- 직원의 터미널에 허용 질문이 떠 있으면, 보낸 글과 엔터가 그 질문의 답이 될 수 있음
- 사람이 누르지 않은 허용이 됨

## 해결

- 결재를 기다리는 동안과 답한 직후 2초는 글을 붙들어 둠. 그 뒤에 차례대로 보냄

## 다시 안 나게

- 시험: `company/tests.rs`의 결재 중 전달 시험
