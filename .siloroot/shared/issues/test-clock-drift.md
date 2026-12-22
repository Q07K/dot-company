---
type: issue
status: 해결
created: 2026-12-22
related: [shared/architecture.md]
---

# 느린 컴퓨터에서 시간 시험이 가끔 실패함

## 문제

- GitHub 자동 검사에서 `blocked_after_restart_opens_screen`이 실패함. 이 PC에서는 통과함

## 원인

- 회사는 만들어질 때 시각을 재고, 시험은 그 뒤에 시각을 따로 잼
- 그 사이가 0.1초를 넘으면 0.9초로 정한 확인이 앱에게는 1초를 넘긴 것이 됨
- 사이를 0.15초로 벌려 같은 실패를 확인함. 앱의 동작은 문제가 아님

## 해결

- 시험이 회사의 시각(`c.now`)에서 시작함. 사이를 벌려도 통과함
