---
type: design
status: 제안
created: 2026-12-22
related: [shared/design/herdr-core-api.md, shared/design/company-mapping.md, shared/decisions/runtime-herdr-core.md]
tags: [herdr, 분석]
---

# herdr 기능 분석

Dot Company가 올라탈 herdr가 무엇이고 무엇을 지원하는지 정리함. 연결 방법은 `shared/design/herdr-core-api.md`, 회사 컨셉과의 대응은 `shared/design/company-mapping.md`에 둠.

- 확인한 날: 2026-12-22
- 기준: herdr-core 0.1.23(커밋 `fae26f2`), Herdr TUI 0.9.5
- 방법: 공식 문서, API 스키마, 변경 기록을 읽음. 직접 실행한 결과가 아님

## 한 줄 요약

- AI 코딩 에이전트를 터미널에서 계속 실행해 두는 프로그램
- 창을 닫아도 에이전트는 계속 일함
- 에이전트를 대신하지 않음. Claude Code, Codex 같은 프로그램을 그대로 실행하고 그 터미널을 관리함

## 제품 구성

| 제품 | 무엇 | Dot Company와의 관계 |
| --- | --- | --- |
| Herdr TUI (`herdr`) | 원래의 herdr. 터미널 안에서 쓰는 앱. 자체 서버를 가짐 | 쓰지 않음 |
| herdr-core (`hc`) | 화면 없이 터미널 실행만 맡는 런타임 | 이 위에 올림 |
| Herdr 앱 | herdr-core를 쓰는 공식 데스크톱 앱 | 같은 자리의 다른 화면 |

- TUI와 core는 에이전트를 공유하지 않음. 한쪽에서 시작한 에이전트는 다른 쪽에 안 보임
- 셋 다 Apache 2.0

## herdr-core가 지원하는 것

### 실행과 유지

- 프로그램마다 터미널 하나. `t7` 같은 주소를 가짐
- 화면을 닫거나 core를 업데이트해도 프로그램은 계속 실행됨
- 재부팅하면 프로그램은 끝남
- `keep`을 켠 터미널은 재부팅 뒤 같은 폴더에서 셸로 돌아옴. 재개 방법을 알려 주는 프로그램(OSC 7577)은 다시 실행됨

### 지시와 대화

- 터미널에 글을 보내고 Enter까지 누름(`send`)
- 사람이 입력 중이면 최대 60초 기다린 뒤 보냄
- 키 입력(`keys`), 하던 일 멈추기(`interrupt`), 화면 읽기(`read`)
- 파일 건네기(`put`)

### 에이전트끼리 협업

- 에이전트가 다른 에이전트를 시작하면 부모와 자식이 됨
- 자식이 끝나거나 막히면 부모에게 알림이 감
- 부모가 끝나면 자식도 끝남. `outlive_parent`로 바꿀 수 있음

### 템플릿

- 실행 명령과 역할 지시를 마크다운 파일 하나로 저장함
- 이름과 할 일만 주면 그 역할로 시작함. 예: `reviewer`
- Windows에서도 `sh`가 PATH에 있어야 함(Git for Windows에 들어 있음)

### 상태

- 에이전트가 OSC 7501이라는 신호로 직접 보고함
- core는 화면 글자를 보고 추측하지 않음. 보고하지 않는 프로그램은 상태가 없음

| 상태 | 뜻 |
| --- | --- |
| `working` | 일하는 중 |
| `idle` | 쉬는 중 |
| `done` | 끝냄 |
| `blocked` | 사람을 기다림. 까닭은 `permission`, `question`, `auth` |
| `error` | 오류 |

- 상태와 함께 제목, 메시지, 진행률(0~100)도 올 수 있음. 프로그램이 보낼 때만 있음

### 여러 컴퓨터

- SSH로 다른 컴퓨터를 등록함
- 그쪽 터미널이 같은 목록에 `vps/t7` 꼴로 보임
- 프로그램과 파일은 그 컴퓨터에 남음

### 화면용 저장소

- 이름 붙은 JSON 문서를 core에 저장하고 읽음(최대 1 MiB)
- 책상 배치, 부서 같은 화면 정보를 둘 후보

## 에이전트별 상태 보고

| 에이전트 | 근거 | 판단 |
| --- | --- | --- |
| Claude Code | 공식 변경 기록: 2.1.295에 추가, 2.1.326에 백그라운드 작업과 신뢰 확인 창 상태 보강 | 지원. 2.1.326 이상 권장 |
| Codex | 0.170.0 실행 파일 안에 OSC 7501 상태 문자열이 있음 | 지원으로 보임. 실행해서 확인 필요 |
| 그 밖 | 확인하지 않음 | 보고하지 않으면 "상태 모름"으로 표시 |

## 못 하는 것

- 화면을 그리지 않음. 화면은 전부 직접 만들어야 함
- 접근 권한을 나누지 않음. core에 연결한 프로그램은 내 계정으로 할 수 있는 일을 다 할 수 있음
- 에이전트를 격리하지 않음. 템플릿의 "수정 금지"는 지시일 뿐 막는 장치가 아님
- 에이전트가 어떤 파일을 고치는지, 토큰을 얼마나 썼는지 알려 주지 않음

## 출처

- [herdr-core README](https://github.com/herdrdev/herdr-core)
- [herdr-core 템플릿](https://github.com/herdrdev/herdr-core/blob/master/docs/templates.md)
- [herdr-core 보안](https://github.com/herdrdev/herdr-core/blob/master/docs/security.md)
- [herdr-core 다른 컴퓨터](https://github.com/herdrdev/herdr-core/blob/master/docs/machines.md)
- [Herdr 소개와 질문](https://herdr.dev/)
- [OSC 7501 규격](https://www.superlogical.com/rex/docs/build/program-status)
- [Claude Code 변경 기록](https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md)
