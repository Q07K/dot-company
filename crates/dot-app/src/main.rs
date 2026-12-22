#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account_view;
mod approval_card;
mod art;
mod chat_view;
mod command_list;
mod inbox_view;
mod keys;
mod office_view;
mod report_view;
mod room_view;
mod shell;
mod staff_view;
mod theme;
mod themes_view;
mod tool_screen;
mod tools_view;
mod worker;

use dot_core::codex;
use eframe::egui::{Context, Ui, ViewportBuilder};
use shell::{Screen, Shell};
use std::{
    io::{Read, Write},
    path::PathBuf,
};
use tokio::sync::oneshot::{self, error::TryRecvError};
use tool_screen::ToolScreen;
use worker::{Attaching, ToWorker, Worker};

/// 붙은 뒤 화면 크기에 맞춰 바뀜.
const FIRST_SIZE: (u16, u16) = (100, 24);

fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref() == Some(codex::TELL) {
        tell();
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Dot Company")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "dot-company",
        options,
        Box::new(|cc| {
            theme::set(&cc.egui_ctx);
            let worker = Worker::start(data_dir(), cc.egui_ctx.clone());
            Ok(Box::new(App {
                shell: Shell::default(),
                worker,
                attaching: None,
                failed: None,
            }))
        }),
    )
}

/// Codex의 훅으로 불림. 켜져 있는 앱에 전하고 답을 돌려줌.
fn tell() {
    let mut said = vec![];
    let heard = std::io::stdin().read_to_end(&mut said).is_ok();
    let answer = match std::env::var_os(codex::DESK) {
        Some(desk) if heard => codex::tell(desk.as_ref(), &said),
        _ => "{}".into(),
    };
    // 받는 쪽이 이미 끝났으면 할 수 있는 것이 없음
    let _ = std::io::stdout().write_all(answer.as_bytes());
}

/// 회사 파일을 두는 곳. `DOT_COMPANY_DIR`로 바꿀 수 있음.
fn data_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("DOT_COMPANY_DIR") {
        return Some(d.into());
    }
    let dirs = directories::ProjectDirs::from("", "", "dot-company")?;
    Some(dirs.data_local_dir().into())
}

struct App {
    shell: Shell,
    worker: Worker,
    attaching: Option<(Screen, oneshot::Receiver<Attaching>)>,
    /// 붙지 못한 화면. 닫았다가 다시 열 때까지 다시 해 보지 않음.
    failed: Option<Screen>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        crisp(ui.ctx());
        let seen = self.worker.seen();
        if let Some(why) = seen.fatal {
            shell::notice(ui, &why);
            return;
        }
        if let Some(why) = seen.refused {
            self.shell.refused = Some(why);
        }
        let Some(view) = seen.view else {
            shell::notice(ui, "건물 문을 여는 중이에요");
            return;
        };
        let want = self.shell.wants_screen(&view);
        self.tool(want);
        for o in self.shell.ui(ui, &view) {
            self.worker.tell(ToWorker::Order(o));
        }
    }
}

impl App {
    /// 보고 있는 도구 화면을 붙이고, 필요 없어지면 뗌.
    fn tool(&mut self, want: Option<Screen>) {
        if self.failed != want {
            self.failed = None;
        }
        self.shell
            .tool
            .take_if(|(who, _)| Some(&*who) != want.as_ref());
        self.attaching
            .take_if(|(who, _)| Some(&*who) != want.as_ref());
        let Some(screen) = want else { return };
        if self.shell.tool.is_some() || self.failed.is_some() {
            return;
        }
        let Some((_, answer)) = &mut self.attaching else {
            let (tx, rx) = oneshot::channel();
            let (cols, rows) = FIRST_SIZE;
            self.worker.tell(ToWorker::Attach {
                screen: screen.clone(),
                cols,
                rows,
                answer: tx,
            });
            self.attaching = Some((screen, rx));
            return;
        };
        let done = match answer.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Closed) => Err("화면을 열지 못했어요".into()),
            Ok(r) => r,
        };
        self.attaching = None;
        match done {
            Ok(a) => {
                let (cols, rows) = FIRST_SIZE;
                self.shell.tool = Some((screen, ToolScreen::new(a, cols, rows)));
            }
            Err(why) => {
                self.shell.refused = Some(why);
                self.failed = Some(screen);
            }
        }
    }
}

/// 픽셀 그림이 흐려지지 않게 화면 배율을 정수로 맞춤.
fn crisp(ctx: &Context) {
    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
    let zoom = native.round().max(1.0) / native;
    if (ctx.zoom_factor() - zoom).abs() > 0.001 {
        ctx.set_zoom_factor(zoom);
    }
}
