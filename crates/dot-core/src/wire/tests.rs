use super::*;

#[test]
fn encodes_header_little_endian() {
    let f = Frame {
        channel: 3,
        kind: Kind::Credit,
        body: vec![0, 1, 0, 0],
    };
    assert_eq!(f.encode(), [3, 0, 0, 0, 1, 4, 0, 0, 0, 0, 1, 0, 0]);
}

#[tokio::test]
async fn reads_two_frames_split_across_reads() {
    let first = Frame {
        channel: 0,
        kind: Kind::Data,
        body: b"{\"id\":1}".to_vec(),
    };
    let second = Frame {
        channel: 7,
        kind: Kind::Close,
        body: vec![],
    };
    let bytes = [first.encode(), second.encode()].concat();
    let mut io = tokio_test::io::Builder::new();
    for part in bytes.chunks(5) {
        io.read(part);
    }
    let mut io = io.build();
    assert_eq!(read_frame(&mut io).await.unwrap(), first);
    assert_eq!(read_frame(&mut io).await.unwrap(), second);
}

#[tokio::test]
async fn rejects_oversized_length() {
    let too_long: u32 = 16 * 1024 * 1024 + 1;
    let mut header = vec![0, 0, 0, 0, 0];
    header.extend(too_long.to_le_bytes());
    // 본문을 읽으려 하면 mock이 끝나 Io 오류가 남
    let mut io = tokio_test::io::Builder::new().read(&header).build();
    assert!(matches!(read_frame(&mut io).await, Err(WireError::TooLarge(n)) if n == too_long));
}

#[tokio::test]
async fn rejects_unknown_kind() {
    let mut io = tokio_test::io::Builder::new()
        .read(&[0, 0, 0, 0, 9, 0, 0, 0, 0])
        .build();
    assert!(matches!(
        read_frame(&mut io).await,
        Err(WireError::UnknownKind(9))
    ));
}
