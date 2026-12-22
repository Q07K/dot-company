//! 건물을 화면과 다른 스레드에서 돌림. 화면은 마지막 모습만 받아 그림.

use crate::{shell::Screen, themes_view};
use dot_core::{
    building::{Building, BuildingOrder, BuildingView, HerdrSessions},
    herdr::{Attached, HerdrError},
    tools::ThisPc,
};
use eframe::egui::Context;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, mpsc},
    time::Duration,
};
use tokio::sync::{
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    oneshot,
};

pub type Attaching = Result<Attached, String>;

pub enum ToWorker {
    Order(BuildingOrder),
    Attach {
        screen: Screen,
        cols: u16,
        rows: u16,
        answer: oneshot::Sender<Attaching>,
    },
}

/// 화면이 볼 것.
#[derive(Default, Clone)]
pub struct Seen {
    pub view: Option<Arc<BuildingView>>,
    /// 방금 거절된 명령의 까닭. 한 번만 줌.
    pub refused: Option<String>,
    /// 앱을 쓸 수 없는 까닭.
    pub fatal: Option<String>,
}

#[derive(Clone)]
struct Board {
    seen: Arc<Mutex<Seen>>,
    ctx: Context,
}

impl Board {
    fn lock(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self, f: impl FnOnce(&mut Seen)) {
        f(&mut self.lock());
        self.ctx.request_repaint();
    }

    /// 바뀐 것이 있을 때만 다시 그리게 함.
    fn show(&self, v: BuildingView) {
        let same = self.lock().view.as_deref() == Some(&v);
        if !same {
            self.write(|s| s.view = Some(Arc::new(v)));
        }
    }
}

pub struct Worker {
    board: Board,
    tx: UnboundedSender<ToWorker>,
    /// 건물을 돌리는 스레드가 끝나면 끊어짐.
    done: mpsc::Receiver<()>,
}

impl Drop for Worker {
    /// 도구실의 터미널을 끝낼 틈을 줌. 오래 걸리면 기다리지 않음.
    fn drop(&mut self) {
        self.tx = unbounded_channel().0;
        let _ = self.done.recv_timeout(Duration::from_secs(5));
    }
}

impl Worker {
    pub fn start(dir: Option<PathBuf>, ctx: Context) -> Self {
        let (tx, rx) = unbounded_channel();
        let board = Board {
            seen: Arc::default(),
            ctx,
        };
        let theirs = board.clone();
        let (end, done) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let _end = end;
            if let Err(why) = work(dir, rx, &theirs) {
                theirs.write(|s| s.fatal = Some(why));
            }
        });
        Self { board, tx, done }
    }

    pub fn tell(&self, t: ToWorker) {
        // 받는 쪽이 끝났으면 까닭이 이미 화면에 있음
        let _ = self.tx.send(t);
    }

    pub fn seen(&self) -> Seen {
        let mut s = self.board.lock();
        let seen = s.clone();
        s.refused = None;
        seen
    }
}

#[tokio::main]
async fn work(
    dir: Option<PathBuf>,
    mut rx: UnboundedReceiver<ToWorker>,
    board: &Board,
) -> Result<(), String> {
    let dir = dir.ok_or("파일을 둘 폴더를 찾지 못했어요")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let _lock = only_one(&dir)?;
    let opened = Building::open(dir, HerdrSessions, ThisPc, themes_view::decode).await;
    let mut building = opened.map_err(|e| e.to_string())?;
    loop {
        board.show(building.view());
        tokio::select! {
            n = building.next() => building.handle(n).await,
            t = rx.recv() => match t {
                // 창이 닫힘. 직원은 계속 일함
                None => {
                    building.leave().await;
                    return Ok(());
                }
                Some(ToWorker::Order(o)) => {
                    if let Err(why) = building.order(o).await {
                        board.write(|s| s.refused = Some(why.to_string()));
                    }
                }
                Some(ToWorker::Attach { screen, cols, rows, answer }) => {
                    let ctx = board.ctx.clone();
                    match screen {
                        // 그사이 층을 옮겼으면 다른 회사의 같은 아이디에 붙지 않게 함
                        Screen::Desk((floor, id)) if building.at() == Some(&floor) => {
                            attach(building.screen(&id, cols, rows), answer, ctx);
                        }
                        Screen::Desk(_) => {}
                        Screen::ToolRoom(_) => {
                            attach(building.tool_screen(cols, rows), answer, ctx);
                        }
                    }
                }
            },
        }
    }
}

/// 두 번 켜면 같은 파일을 서로 덮어쓰므로 하나만 켜지게 함.
fn only_one(dir: &Path) -> Result<std::fs::File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("lock"))
        .map_err(|_| "Dot Company가 이미 켜져 있어요".into())
}

fn attach(
    joining: Option<impl Future<Output = Result<Attached, HerdrError>> + Send + 'static>,
    answer: oneshot::Sender<Attaching>,
    ctx: Context,
) {
    let Some(joining) = joining else {
        return;
    };
    tokio::spawn(async move {
        let joined = joining.await.map_err(|e| e.to_string());
        let joined = joined.map(|mut a| {
            let (tx, rx) = unbounded_channel();
            let mut from = std::mem::replace(&mut a.output, rx);
            let ctx = ctx.clone();
            tokio::spawn(async move {
                while let Some(b) = from.recv().await {
                    if tx.send(b).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
                drop(tx);
                ctx.request_repaint();
            });
            a
        });
        let _ = answer.send(joined);
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_app_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let first = only_one(dir.path()).unwrap();
        assert!(only_one(dir.path()).is_err());
        drop(first);
        assert!(only_one(dir.path()).is_ok());
    }
}
