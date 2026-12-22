---
type: design
status: 제안
created: 2026-12-22
related: [shared/design/herdr-analysis.md, shared/decisions/rust-egui.md]
tags: [herdr, API]
---

# herdr-core 연결 방법

GUI가 herdr-core에 붙을 때 쓸 API를 정리함. `shared/design/herdr-analysis.md`의 기능을 실제로 부르는 법임.

- 기준: herdr-core 0.1.23, API 메서드 49개
- 전체 목록은 `hc schema`로 뽑을 수 있음(OpenRPC)
- API는 프리뷰 단계(0.x). 기존 클라이언트를 깨는 변경은 저장소 테스트가 막음

## 연결

| 항목 | 내용 |
| --- | --- |
| Windows | named pipe |
| Linux, macOS | Unix 소켓 |
| 대안 | `hc connect`를 실행해 표준 입출력으로 같은 대화를 함 |
| 형식 | JSON-RPC 2.0, 한 줄에 메시지 하나 |
| 터미널 화면 | `hello`에 `framed: true`를 보내 바이너리 프레임 방식으로 바꾼 뒤 사용 |

- herdr-core는 실행 파일로만 나옴. Rust 라이브러리로 가져다 쓸 수 없어 통신 코드를 직접 만듦

## 화면별로 부를 것

| 화면에서 하는 일 | 메서드 | 알아 둘 것 |
| --- | --- | --- |
| 직원 목록 | `terminal.list` | 이름, 상태, 부모, 폴더, 라벨이 들어 있음 |
| 변화 받기 | `events.subscribe` | 첫 응답에 전체 목록, 그 뒤 변화만 옴 |
| 직무 목록 | `templates.list` | 이름과 설명 |
| 채용 | `terminal.run` | 템플릿 이름이나 명령, 폴더, 라벨을 줌 |
| 업무 지시 | `terminal.send` | `blocked`면 거절됨. 강제 옵션은 쓰지 않음 |
| 멈춤 | `terminal.interrupt` | 결과를 보고만 함. 더 세게 끝내지 않음 |
| 퇴근(종료) | `terminal.kill` | 프로그램을 끝냄. 되돌릴 수 없음 |
| 실제 터미널 | `terminal.attach` | 바이너리 프레임 방식에서만 됨 |
| 화면 정보 저장 | `doc.get`, `doc.set` | 버전이 맞을 때만 저장됨 |

## 변화 받기

- 이벤트마다 번호(`seq`)가 1씩 오름
- 15초마다 살아 있다는 신호(`heartbeat`)가 옴
- 늦게 읽으면 `missed`와 함께 전체 목록을 다시 줌. 그 번호 이하 이벤트는 버림
- core가 다시 시작하면 번호가 처음부터임. 다시 연결하면 목록부터 새로 받음

## 터미널 화면

- 붙으면 지금 화면을 먼저 받고, 이어서 프로그램 출력이 그대로 옴
- 화면 해석과 그리기는 GUI 몫
- 키 입력을 터미널 신호로 바꾸는 것도 GUI 몫. core는 바꿔 주지 않음
- Windows 프로그램이 win32 입력 방식(`CSI ?9001h`)을 요구하면 그 형식으로 키를 보내야 함
- 읽은 만큼 `CREDIT`을 돌려줘야 출력이 계속 옴. 처음 허용량은 256 KiB
- 크기를 바꾸거나 입력하면 그 화면이 터미널 크기의 주인이 됨. 구경만 할 때는 `observe`를 씀

## 이름 제약

- 터미널 이름은 영문 소문자, 숫자, `-`, `_`, `.`만 되고 32자까지
- "민트", "보리" 같은 한글 이름은 못 씀
- 한글 이름은 라벨이나 GUI 쪽 저장소에 둬야 함. 라벨에는 한글이 됨

## 실행해서 확인할 것

- [x] Windows named pipe로 Rust에서 연결: tokio named pipe로 됨. 파이프 이름은 `\\.\pipe\herdr-core-<사용자>-<세션>.sock`
- [x] 라벨 값에 한글 저장: 됨
- [x] Claude Code 상태 이벤트: `idle`, `working`, `done`, `blocked`가 바뀌는 즉시 옴. 일하는 동안 `msg`에 지금 하는 일이 담김(예: `Reading README.md`)
- [x] Codex 상태 이벤트: `idle`, `working`, `error`가 옴. 결재 요청은 아직 못 봄. 자세한 것은 `shared/design/tool-connections.md`
- [x] 결재 요청 메시지: `kind: permission`과 `msg: approve Update: <파일>`이 담김. 이때 `terminal.send`는 거절됨(`kind: blocked`)
- [x] win32 입력 방식으로 한글 전달: 됨. 일반 UTF-8로 보내도 똑같이 들어감
- [x] 한글 입력기로 직접 칠 때: 사용자가 친 세 문장이 모두 정확함. 겹받침, 영문과 숫자 섞기 포함
- [ ] 조합 키(Ctrl, Alt)

## 출처

- [API 설명](https://github.com/herdrdev/herdr-core/blob/master/schema/README.md)
- [API 스키마](https://github.com/herdrdev/herdr-core/blob/master/schema/hc.openrpc.json)
