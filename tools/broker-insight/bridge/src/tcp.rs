use std::{io::ErrorKind, net::SocketAddr};

use anyhow::{Context, Result};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use crate::{
    capture::{Capture, Source},
    decode::read_msgpack,
    message::MAX_FRAME_BYTES,
};

pub async fn relay(listen: SocketAddr, upstream: SocketAddr, capture: &Capture) -> Result<()> {
    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("listen on {listen}"))?;
    eprintln!("Relaying {} to {upstream}", listener.local_addr()?);
    let (node, peer) = listener.accept().await.context("accept TCP node")?;
    let broker = TcpStream::connect(upstream)
        .await
        .with_context(|| format!("connect to broker at {upstream}"))?;
    node.set_nodelay(true)
        .context("set TCP_NODELAY on node socket")?;
    broker
        .set_nodelay(true)
        .context("set TCP_NODELAY on broker socket")?;
    eprintln!("Connected {peer} to {upstream}");

    let (node_read, node_write) = node.into_split();
    let (broker_read, broker_write) = broker.into_split();
    tokio::try_join!(
        forward(node_read, broker_write, "node_to_broker", capture),
        forward(broker_read, node_write, "broker_to_node", capture),
    )?;
    Ok(())
}

async fn forward(
    mut reader: impl AsyncRead + Unpin,
    mut writer: impl AsyncWrite + Unpin,
    direction: &'static str,
    capture: &Capture,
) -> Result<()> {
    let mut chunk = [0; 8192];
    let mut pending = Vec::new();
    loop {
        let size = reader.read(&mut chunk).await?;
        if size == 0 {
            if !pending.is_empty() {
                eprintln!("Incomplete MessagePack value at EOF ({direction})");
            }
            writer.shutdown().await?;
            return Ok(());
        }
        writer.write_all(&chunk[..size]).await?;
        pending.extend_from_slice(&chunk[..size]);
        if !inspect_frames(&mut pending, direction, |frame| {
            capture.write(Source::Tcp { direction }, frame)
        })? {
            // There is no length prefix to find the next frame after a decode failure.
            tokio::io::copy(&mut reader, &mut writer).await?;
            writer.shutdown().await?;
            return Ok(());
        }
    }
}

fn inspect_frames(
    pending: &mut Vec<u8>,
    direction: &str,
    mut emit: impl FnMut(&[u8]) -> Result<()>,
) -> Result<bool> {
    let mut remaining = pending.as_slice();
    while !remaining.is_empty() {
        let start = remaining;
        let limit = start.len().min(MAX_FRAME_BYTES);
        let mut frame = &start[..limit];
        match read_msgpack(&mut frame) {
            Ok(_) => {
                let size = limit - frame.len();
                emit(&start[..size])?;
                remaining = &start[size..];
            }
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => {
                if limit < MAX_FRAME_BYTES {
                    break;
                }
                eprintln!("Stopped inspecting {direction}: frame exceeds {MAX_FRAME_BYTES} bytes");
                return Ok(false);
            }
            Err(error) => {
                eprintln!("Stopped inspecting {direction}: {error}");
                return Ok(false);
            }
        }
    }
    let consumed = pending.len() - remaining.len();
    pending.drain(..consumed);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_complete_values_across_tcp_reads() -> Result<()> {
        let first = rmp_serde::to_vec("first")?;
        let second = rmp_serde::to_vec_named(&[42, 17])?;
        let mut pending = first[..2].to_vec();
        let mut frames = Vec::new();
        let mut emit = |frame: &[u8]| {
            frames.push(frame.to_vec());
            Ok(())
        };

        assert!(inspect_frames(&mut pending, "test", &mut emit)?);
        assert_eq!(pending, first[..2]);

        pending.extend_from_slice(&first[2..]);
        pending.extend_from_slice(&second);
        assert!(inspect_frames(&mut pending, "test", emit)?);
        assert!(pending.is_empty());
        assert_eq!(frames, [first, second]);
        Ok(())
    }
}
