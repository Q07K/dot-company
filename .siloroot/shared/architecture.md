---
type: architecture
status: 사용 중
created: 2026-12-22
related: [shared/design/employee-management.md, shared/design/floors.md, shared/design/employee-chat.md, shared/design/herdr-core-api.md, shared/design/meeting.md, shared/design/report.md, shared/design/tool-connections.md]
---

# 시스템 개요

구조가 바뀌면 이 문서도 같이 고침.

## 부품

| 부품 | 하는 일 |
| --- | --- |
| `crates/dot-core` | 화면이 없는 부분. 혼자 시험할 수 있음 |
| `building.rs` | 건물. 층을 열고 닫음. 층마다 herdr 세션, 훅 서버, 폴더가 따로임. 도구실은 건물 전체가 같이 씀 |
| `tools.rs` | 도구와 모델 목록, 실행 방법, 연결 확인 |
| `account.rs` | 도구가 알려 주는 모델 목록과 사용 한도. 파일에 저장하지 않음 |
| `commands.rs` | 채팅에서 쓰는 명령. 기본 명령의 표, 회사 폴더에서 도구에 묻기, 찾기 |
| `company.rs` | 회사 하나. 직원의 출근, 말, 결재, 상태. 다른 층을 모름 |
| `herdr.rs`, `wire.rs` | herdr-core와 통신 |
| `claude.rs` | Claude Code 실행 인자, 훅 설정 파일, 훅 내용 읽기 |
| `codex.rs` | Codex 실행 인자, 훅 내용을 훅 서버에 전하기(`--tell`) |
| `hooks.rs` | 훅을 받는 서버. `127.0.0.1`에만 열고 직원마다 열쇠가 다름 |
| `chat.rs` | 훅을 채팅 항목으로 바꿈 |
| `report.rs` | 업무 보고서. 직원에게 줄 양식, 마지막 말에서 읽기, 보고를 받으며 하는 말 |
| `meeting.rs` | 회의 하나. 차례, 동의, 보고서 읽기. 직원과 통신하지 않음 |
| `employee.rs` | 직원과 직무. 역할 글 만들기 |
| `store.rs` | 회사, 직무, 채팅, 회의를 파일로 저장. 옛 파일의 빈 칸을 채움 |
| `themes.rs` | 테마 파일 읽기와 고치기, 대비 맞추기, 참고 그림에서 색 뽑기 |
| `crates/dot-app` | 화면 |
| `worker.rs` | 건물을 다른 스레드에서 돌리고 바뀐 모습만 화면에 넘김 |
| `shell.rs` | 화면 배치: 위 띠, 층, 오른쪽 칸, 대화 상자 |
| `office_view.rs`, `art.rs` | 사무실과 그 안의 직원, 픽셀 그림 |
| `theme.rs` | 지금 층의 테마에서 온 색, 글꼴, 공통 부품. 약속은 `shared/conventions/screen-parts.md` |
| `chat_view.rs`, `approval_card.rs` | 채팅, 결재 요청 칸 |
| `command_list.rs` | 채팅에서 `/`를 치면 뜨는 명령 목록 |
| `staff_view.rs` | 인사팀: 명부, 채용 지원서, 직원 정보, 직무. 처음 권하는 이름과 모습도 여기서 정함 |
| `inbox_view.rs` | 결재함. 나를 기다리는 일을 모으는 `papers`는 목록과 위 띠의 수도 씀 |
| `report_view.rs` | 업무 보고서: 결재함의 보고 서류, 채팅의 카드 |
| `room_view.rs` | 회의실: 소집, 회의, 검토 보고서 |
| `tools_view.rs` | 도구실: 도구, 모델, 앱 안 터미널. 채용할 때 도구 고르기 |
| `account_view.rs` | 모델과 사고 수준 고르는 칸, 사용 한도 |
| `themes_view.rs` | 테마 관리: 고르기, 고치기, 새로 만들기 |
| `tool_screen.rs`, `keys.rs` | 도구 화면 그리기, 키 입력 보내기 |

## 흐름

- 말 보내기: 채팅 → `Building` → `Company` → herdr-core의 `terminal.send` → Claude Code
- 답 받기: Claude Code → 훅 서버 → `Company` → 채팅 → 화면
- Codex의 답 받기: Codex → `dot-company --tell` → 훅 서버. 그 뒤는 같음
- 출근: `Tools::launch`가 도구마다 실행 인자와 환경 변수를 만듦 → herdr-core의 `terminal.run`
- 직원 고치기: 인사팀 → `Company`가 명부에 저장 → 다음 출근 때 역할 파일과 실행 인자에 들어감. 도구, 모델, 사고 수준은 퇴근한 뒤에 바뀜
- 모델 목록과 사용 한도: `Building`이 도구를 창 없이 켜서 물음(`Probe::talk`) → 답을 `Account`에 둠 → 도구실과 채용 칸
- 해고: 출근해 있으면 퇴근 → 터미널이 끝난 것을 확인 → 명부에서 뺌
- 도구실의 터미널: 층과 상관없는 herdr 세션 `dot-tools`에서 엶. 닫으면 세션도 끔
- 결재: 훅이 답을 기다림 → 결재 요청 칸 → 사람이 누름 → 훅의 답으로 돌려줌. 답이 없으면 Claude Code가 계속 기다림
- 업무 보고: 마지막 말(Stop 훅) → `chat.rs`가 `report.rs`로 읽어 보고서 항목으로 만듦 → 결재함 → 사람이 누름 → `Order::TakeReport` → 채팅 기록에 "받았음"을 적고, 할 말이 있으면 말 보내기와 같은 길로 보냄
- 회의: `Company`가 `Meeting`에서 다음 차례를 받아 직원에게 보냄 → 답이 끝나면(Stop 훅) 회의에 넣음 → 다음 차례
- 결재를 기다리는 직원에게 보낸 말은 붙들어 뒀다가 답한 뒤에 보냄: `shared/issues/text-answers-approval.md`
- 상태: Claude Code → herdr-core 이벤트 → 직원 상태
- 층 열고 닫기: 층마다 뒤에서 차례대로 함. 한 층이 느려도 다른 층은 기다리지 않음
- 도구 화면: herdr-core의 `terminal.attach` → 화면. 보고 있는 직원만 붙음

- 테마: `Building`이 테마 폴더를 0.8초마다 봄 → 바뀌면 다시 읽음 → 화면이 지금 층의 테마를 입음. `Company`는 고른 테마의 아이디만 앎

## 저장하는 곳

- `%LOCALAPPDATA%\dot-company\data`. 환경 변수 `DOT_COMPANY_DIR`로 바꿀 수 있음
- 테마는 그 안의 `themes` 폴더. 꼴은 `shared/design/themes.md`
- 같은 폴더로 앱을 두 번 켤 수 없음

## 고칠 때

- 도구를 더할 때: `tools.rs`의 `launch`와 `check`, `shared/design/tool-connections.md`
- 도구의 버전이 오를 때: 한도와 모델 목록을 읽는 칸이 그대로인지 도구실에서 확인. `account.rs`, `shared/design/tool-connections.md`. 새로 생기거나 없어진 명령은 `commands.rs`의 표에서 고침
- 로컬 모델의 환경 변수: 로그인 토큰이 새지 않는지 가짜 서버로 다시 확인. `shared/design/local-models.md`
- 훅 종류나 내용: `claude.rs`, `chat.rs`, `shared/design/employee-chat.md`. Claude Code와 Codex가 같은 이름의 훅을 다르게 쓸 수 있음. 명령이 실패했을 때가 그러함
- 보고 양식: `report.rs`의 `FORM`과 읽는 곳을 함께 고침. 채팅 기록을 다시 읽으므로 옛 양식의 글도 읽혀야 함. `shared/design/report.md`
- herdr-core 판올림: `herdr.rs`, `shared/design/herdr-core-api.md`
- 결재 버튼: 사람이 누르지 않은 허용이 나가지 않는지 `chat_view/tests.rs`와 `shell/inbox_tests.rs`로 확인
- 기다리는 까닭: `company.rs`의 `waits` 한 곳에서 정함. 목록, 결재함, 층의 수가 모두 따름
- 저장하는 칸: 옛 파일도 읽히게 `#[serde(default)]`를 붙이고 `store/tests.rs`에 옛 파일 시험을 더함
- 직원에게 알려 줄 글: `employee.rs`의 `role_text`와 직무 지시 글. `shared/design/employee-management.md`
- 화면의 색이나 그림을 더할 때: `themes.rs`의 `SLOTS`, `OFFICE`, `PARTS`와 네 테마 파일. 글자색이면 `PAIRS`에 대비를 더함
- 화면: `shots` 시험이 그림 파일을 만듦. 눈으로 확인
