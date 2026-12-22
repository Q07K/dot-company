---
type: issue
status: 해결
created: 2026-12-22
related: [shared/architecture.md]
---

# 화면을 그리는 시험 둘이 함께 돌면 죽음

## 문제

- `cargo test -- --include-ignored`가 0xc0000005로 끝남

## 원인

- 그림 파일을 만드는 시험 둘이 동시에 그래픽 장치를 씀. 하나씩 돌리면 죽지 않음

## 해결

- 그림을 만드는 시험은 `shots` 하나만 둠. 새 화면은 그 안에서 차례로 그림
