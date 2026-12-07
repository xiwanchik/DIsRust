//! Experimental Gateway-only transport. No listener, proxy, packet capture,
//! driver or global settings. Direct path uses the original TCP stream.
use std::{io, pin::Pin, task::{Context, Poll}, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf, DuplexStream};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, tungstenite::{Error, handshake::client::Request, protocol::WebSocketConfig}};

const MAX_RECORD: usize = 16_384;
const BUFFER: usize = 32 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) enum GatewayIo {
    Direct(TcpStream),
    Reframed { stream: DuplexStream, _worker: AbortOnDrop },
}
pub(crate) struct AbortOnDrop(JoinHandle<()>);
impl Drop for AbortOnDrop {
    fn drop(&mut self) { self.0.abort(); }
}
impl AsyncRead for GatewayIo {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Direct(s) => Pin::new(s).poll_read(cx, buf),
            Self::Reframed { stream, .. } => Pin::new(stream).poll_read(cx, buf),
        }
    }
}
impl AsyncWrite for GatewayIo {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Direct(s) => Pin::new(s).poll_write(cx, buf),
            Self::Reframed { stream, .. } => Pin::new(stream).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Direct(s) => Pin::new(s).poll_flush(cx),
            Self::Reframed { stream, .. } => Pin::new(stream).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Direct(s) => Pin::new(s).poll_shutdown(cx),
            Self::Reframed { stream, .. } => Pin::new(stream).poll_shutdown(cx),
        }
    }
}

pub(crate) async fn reframe_initial<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(input: &mut R, out: &mut W) -> io::Result<()> {
    let mut header = [0; 5];
    input.read_exact(&mut header).await?;
    let len = u16::from_be_bytes([header[3], header[4]]) as usize;
    if header[0] != 22 || header[1] != 3 || !(1..=3).contains(&header[2]) || !(8..=MAX_RECORD).contains(&len) {
        return out.write_all(&header).await;
    }
    let mut payload = vec![0; len];
    input.read_exact(&mut payload).await?;
    if payload[0] != 1 {
        out.write_all(&header).await?;
        return out.write_all(&payload).await;
    }
    let cut = len / 2;
    for part in [&payload[..cut], &payload[cut..]] {
        let size = (part.len() as u16).to_be_bytes();
        out.write_all(&[header[0], header[1], header[2], size[0], size[1]]).await?;
        out.write_all(part).await?;
    }
    Ok(())
}

fn reframe(socket: TcpStream) -> GatewayIo {
    let (stream, mut peer) = tokio::io::duplex(BUFFER);
    let worker = tokio::spawn(async move {
        let mut socket = socket;
        // Only the first TLS record is buffered. The rest is streamed by
        // Tokio with bounded buffers and no artificial gateway lifetime.
        if !matches!(tokio::time::timeout(CONNECT_TIMEOUT, reframe_initial(&mut peer, &mut socket)).await, Ok(Ok(()))) {
            return;
        }
        let _ = tokio::io::copy_bidirectional(&mut peer, &mut socket).await;
    });
    GatewayIo::Reframed { stream, _worker: AbortOnDrop(worker) }
}

type Socket = WebSocketStream<MaybeTlsStream<GatewayIo>>;

async fn attempt(request: Request, config: WebSocketConfig, use_reframe: bool) -> Result<Socket, Error> {
    let connect = async {
        let host = request.uri().host().ok_or_else(|| Error::Io(io::Error::new(io::ErrorKind::InvalidInput, "missing gateway host")))?;
        // Validate independently of caller. No arbitrary host/port, plaintext,
        // redirects, custom TLS connector or credentials in the handshake.
        if request.uri().scheme_str() != Some("wss")
            || request.uri().port_u16().unwrap_or(443) != 443
            || !(host == "discord.gg" || host.ends_with(".discord.gg"))
            || request.uri().authority().is_some_and(|a| a.as_str().contains('@')) {
            return Err(Error::Io(io::Error::new(io::ErrorKind::InvalidInput, "untrusted gateway")));
        }
        let socket = TcpStream::connect((host, 443)).await?;
        let stream = if use_reframe { reframe(socket) } else { GatewayIo::Direct(socket) };
        let (ws, _) = tokio_tungstenite::client_async_tls_with_config(request, stream, Some(config), None).await?;
        Ok(ws)
    };
    tokio::time::timeout(CONNECT_TIMEOUT, connect).await
        .unwrap_or_else(|_| Err(Error::Io(io::Error::new(io::ErrorKind::TimedOut, "gateway handshake timed out"))))
}

fn retryable(error: &Error) -> bool {
    // Never retry certificate/TLS errors, HTTP errors or protocol errors.
    matches!(error, Error::Io(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted | io::ErrorKind::UnexpectedEof))
}

pub(crate) async fn connect(request: Request, config: WebSocketConfig) -> Result<Socket, Error> {
    // Explicit developer opt-in. The normal direct attempt is always first.
    if std::env::var("DISRUST_EXPERIMENTAL_GATEWAY_REFRAME").as_deref() != Ok("1") {
        return attempt(request, config, false).await;
    }
    match attempt(request.clone(), config, false).await {
        Err(e) if retryable(&e) => {
            log::info!("gateway: direct transport unavailable; trying experimental scoped TLS transport");
            attempt(request, config, true).await
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn first_record_only() {
        let mut input = &[22,3,1,0,8,1,0,0,4,5,6,7,8,23,3,3,0,1,42][..];
        let mut out = Vec::new();
        reframe_initial(&mut input, &mut out).await.unwrap();
        assert_eq!(out, vec![22,3,1,0,4,1,0,0,4,22,3,1,0,4,5,6,7,8]);
        assert_eq!(input, &[23,3,3,0,1,42]);
    }

    #[tokio::test]
    async fn unknown_record_passes_header_only() {
        let mut input = &[23,3,3,0,2,1,2][..];
        let mut out = Vec::new();
        reframe_initial(&mut input, &mut out).await.unwrap();
        assert_eq!(out, &[23,3,3,0,2]);
        assert_eq!(input, &[1,2]);
    }

    #[tokio::test]
    async fn dropping_stream_releases_owned_tcp() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        let (mut remote, _) = listener.accept().await.unwrap();
        let stream = reframe(socket);
        drop(stream);
        let mut byte = [0;1];
        assert_eq!(tokio::time::timeout(Duration::from_secs(2), remote.read(&mut byte)).await.unwrap().unwrap(), 0);
    }

    #[test]
    fn only_selected_io_errors_retry() {
        assert!(retryable(&Error::Io(io::ErrorKind::TimedOut.into())));
        assert!(retryable(&Error::Io(io::ErrorKind::ConnectionReset.into())));
        assert!(!retryable(&Error::Io(io::ErrorKind::PermissionDenied.into())));
        assert!(!retryable(&Error::ConnectionClosed));
    }
}
