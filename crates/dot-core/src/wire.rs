//! herdr-core의 바이너리 프레임. 머리글 9바이트(channel u32 LE, kind u8, 길이 u32 LE) 뒤에 본문이 옴.

use tokio::io::{AsyncRead, AsyncReadExt};

/// 이보다 긴 본문은 잘못된 연결로 봄.
const MAX_BODY: u32 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Data = 0,
    Credit = 1,
    Close = 2,
    Resize = 3,
    Focus = 4,
    Facts = 5,
    AutomaticInput = 6,
    SizeControl = 7,
}

impl Kind {
    fn from_byte(b: u8) -> Option<Self> {
        Some(match b {
            0 => Self::Data,
            1 => Self::Credit,
            2 => Self::Close,
            3 => Self::Resize,
            4 => Self::Focus,
            5 => Self::Facts,
            6 => Self::AutomaticInput,
            7 => Self::SizeControl,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub channel: u32,
    pub kind: Kind,
    pub body: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum WireError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("모르는 프레임 종류 {0}")]
    UnknownKind(u8),
    #[error("프레임이 너무 김: {0}바이트")]
    TooLarge(u32),
}

impl Frame {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(9 + self.body.len());
        out.extend(self.channel.to_le_bytes());
        out.push(self.kind as u8);
        out.extend((self.body.len() as u32).to_le_bytes());
        out.extend(&self.body);
        out
    }
}

pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Frame, WireError> {
    let channel = r.read_u32_le().await?;
    let kind = r.read_u8().await?;
    let len = r.read_u32_le().await?;
    let kind = Kind::from_byte(kind).ok_or(WireError::UnknownKind(kind))?;
    if len > MAX_BODY {
        return Err(WireError::TooLarge(len));
    }
    let mut body = vec![0; len as usize];
    r.read_exact(&mut body).await?;
    Ok(Frame {
        channel,
        kind,
        body,
    })
}

#[cfg(test)]
mod tests;
