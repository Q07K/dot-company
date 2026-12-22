---
type: decision
status: 확정
created: 2026-12-22
related: [shared/design/herdr-analysis.md, shared/decisions/rust-egui.md]
tags: [herdr]
---

# herdr-core 위에 올림

## 맥락

- herdr는 TUI와 herdr-core 두 갈래로 나뉨
- 둘은 에이전트를 공유하지 않아 하나를 골라야 함

## 정한 것 (AI 제안, 사용자가 첫 버전 범위와 함께 확정, 2026-12-22)

- 기존 TUI가 아니라 herdr-core를 씀

## 버린 것

- Herdr TUI
    - 자체 화면과 배치를 가진 앱이라 회사 화면과 역할이 겹침
    - Windows에서 터미널에 직접 붙는 기능(`herdr terminal attach`)을 지원하지 않음

## 근거

- 공식 사이트가 herdr-core 위에 앱을 직접 만들 수 있다고 안내함
- API가 스키마로 공개되어 있고 Windows를 지원함
- 상태를 추측하지 않고 에이전트의 보고만 씀. 화면이 거짓을 보여 줄 일이 적음

- 기술 시험을 통과함(2026-12-22, Windows, herdr-core 0.1.23, Claude Code 2.1.318)
    - 출근, 상태 받기, 결재 요청, 터미널 표시, 한글 입력, 보고서까지 이어짐
    - 자세한 결과는 `shared/design/herdr-core-api.md`, `shared/design/report.md`

## 감수할 것

- 기존 TUI에서 실행 중인 에이전트는 안 보임
- 상태를 보고하지 않는 에이전트는 "상태 모름"으로 보임
- API가 0.x 프리뷰 단계임
- Windows에서 `sh` 위치를 앱이 알려 줘야 함: `shared/issues/sh-not-on-path.md`

## 반영

- 코드: 아직
- 문서: `shared/design/herdr-core-api.md`
