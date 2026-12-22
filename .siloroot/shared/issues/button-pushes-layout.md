---
type: issue
status: 해결
created: 2026-12-22
related: [shared/conventions/screen-parts.md]
tags: [egui, 화면]
---

# 버튼을 누르면 아래 칸이 움직임

## 겪은 일

- 버튼을 누르는 순간 버튼이 커지고 아래의 칸이 밀렸다 돌아옴

## 원인

- egui의 `Button`은 상태마다 테두리 두께로 안쪽 여백을 계산함
- 누를 때의 두께만 기본값(1)으로 남아 있고 그리는 두께는 3이라, 누르는 동안 버튼이 커짐
- 같은 흔들림이 세 곳 더 있었음: 퇴근을 되묻는 줄, 알림 띠, 스크롤 막대

## 해결

- 버튼 크기를 글로만 정함(`theme::button`)
- 되묻는 말은 있던 줄을 대신하고, 알림은 사무실 위에 띄우고, 막대 자리는 늘 비워 둠

## 다시 안 나게

- 시험: `nothing_moves_when_a_button_is_hovered_or_pressed`. 모든 화면의 버튼을 올리고 눌러 보며 자리를 견줌
