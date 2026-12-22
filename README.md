# Dot Company (도트 컴퍼니)

> Run your AI coding agents as a pixel-art company, powered by herdr.

Dot Company는 AI 코딩 에이전트를 픽셀 그래픽 회사의 직원으로 보여 주는 데스크톱 앱입니다. 직원을 채용해 업무를 맡기고, 누가 일하는 중이고 누가 내 답을 기다리는지 한 화면에서 보는 것을 목표로 합니다.

**지금은 만드는 중입니다.** 회사를 들이고, Claude Code 직원을 채용하고, 채팅으로 일을 맡기는 데까지 됩니다. 직원은 픽셀 그래픽 사무실에 나와 있고, 상태에 따라 책상이나 쉬는 곳으로 자리를 옮깁니다. 회의실에 직원을 모아 검토할 내용을 전달하면, 직원끼리 의견을 주고받은 뒤 검토 보고서를 가져옵니다. 결재함과 도구 설정 화면은 아직 없습니다.

## 실행해 보기

Windows에서만 동작합니다. 먼저 아래 세 가지가 필요합니다.

- [herdr-core](https://github.com/herdrdev/herdr-core) 0.1.23
- [Claude Code](https://claude.com/claude-code). 터미널에서 한 번 실행해 로그인해 두세요.
- [Rust](https://rustup.rs)

저장소를 받은 뒤 이 폴더에서 실행합니다.

```powershell
cargo run --release
```

오른쪽에서 일할 폴더를 골라 회사를 들이고, 이어서 첫 직원을 채용하면 바로 출근합니다. 사무실에서 직원을 누르면 채팅이 열립니다. 처음 쓰는 폴더라면 Claude Code가 이 폴더를 믿을지 먼저 묻습니다. 채팅 아래에 열리는 도구 화면에서 직접 답해 주세요.

앱을 닫아도 직원은 계속 일합니다. 멈추게 하려면 직원을 퇴근시키거나 층의 문을 닫으세요.

### 회의는 어떻게 하나요

위쪽의 **회의실**을 누르고 검토할 내용을 적은 뒤 직원을 두 명에서 네 명까지 고릅니다. 직원들은 한 명씩 차례로 말하고, 모두 동의하거나 정한 횟수만큼 말하면 회의가 끝납니다. 도중에 의견을 더하면 다음 차례인 직원부터 듣습니다. 회의 중에는 파일을 고치지 말라고 지시하지만, 지시일 뿐 막는 장치는 아닙니다. 직원이 말할 때마다 Claude 사용량이 듭니다.

### 직원이 언제 허락을 구하나요

앱은 여러분이 Claude Code에 정해 둔 기준을 그대로 따릅니다. 묻지 않고 고치게 해 두었다면 채팅에도 결재 요청이 뜨지 않습니다. 결재 요청이 오면 바꿀 내용을 보여 주고, 여러분이 허용을 누르기 전에는 진행하지 않습니다.

## 어떻게 동작하나요

에이전트를 실제로 실행하는 일은 [herdr-core](https://github.com/herdrdev/herdr-core)가 맡습니다. herdr-core는 창을 닫아도 에이전트가 계속 일하도록 터미널을 유지해 주는 프로그램입니다. Dot Company는 여기에 연결해 회사 화면을 그리고, 사용자의 지시를 에이전트에게 전달합니다.

직원과의 채팅은 Claude Code의 훅으로 만듭니다. 훅은 Claude Code가 말을 하거나 파일을 고치기 전에 다른 프로그램에 알려 주는 기능입니다. 이 알림은 내 컴퓨터 안에서만 오가고, 여러분의 Claude Code 설정 파일은 고치지 않습니다.

앱은 Rust와 [egui](https://github.com/emilk/egui)로 만듭니다.

## 문서

기획과 분석 문서는 [`.siloroot/shared`](.siloroot/shared)에 있습니다. 처음이라면 [herdr 기능 분석](.siloroot/shared/design/herdr-analysis.md)과 [회사와 herdr 대응표](.siloroot/shared/design/company-mapping.md)부터 읽어 보세요.

## 라이선스

[Apache License 2.0](LICENSE)

Dot Company는 독립 프로젝트이며 herdr의 공식 제품이 아닙니다.
