//! herdr 세션 하나의 터미널을 찍음: `cargo run -p dot-core --example ls -- <세션>`

use dot_core::herdr::{CoreEvent, pipe_for, watch};

#[tokio::main]
async fn main() {
    let session = std::env::args().nth(1).unwrap_or_else(|| "default".into());
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(watch(pipe_for(&session), tx));
    match rx.recv().await {
        Some(CoreEvent::Snapshot(list)) => {
            for t in list {
                let state = t.status.map_or("상태 없음".into(), |s| s.state);
                println!("{} {} {state}", t.address, t.name.unwrap_or_default());
            }
        }
        _ => println!("{session} 세션이 꺼져 있음"),
    }
}
