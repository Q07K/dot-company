---
type: issue
status: 해결
created: 2026-12-22
related: [shared/design/tool-connections.md, shared/architecture.md]
tags: [터미널, Windows]
---

# 앱 안 터미널의 글이 한 줄 위에 그려짐

## 겪은 일

- 도구실의 터미널에서 글을 치면 입력 줄이 사라지고, 친 글이 한 줄 위에 나옴
- 화면을 통째로 다시 그리는 도구(Claude Code)에서는 드러나지 않았음

## 원인

- 앱은 24줄로 붙은 뒤 창에 맞춰 줄 수를 늘림
- 줄 수가 늘 때 `alacritty_terminal`은 지나간 줄을 위에서 끌어옴. Windows의 터미널은 아래에 빈 줄을 더함
- 둘의 줄 번호가 달라져 그 뒤에 오는 글이 어긋남

## 해결

- 줄 수를 늘린 뒤 끌어온 만큼 다시 위로 올림(`tool_screen.rs`의 `fit`)

## 다시 안 나게

- 시험: `growing_adds_lines_below`
- 진짜 창에서 확인할 때는 창이 앞에 있어야 터미널이 키를 받음. 뒤에 있는 창에 키를 보내고 "입력이 안 된다"고 잘못 판단한 적이 있음
