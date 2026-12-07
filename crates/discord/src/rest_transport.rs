//! Experimental REST-only transport. The loopback CONNECT listener is scoped
//! to an ephemeral secret and one destination. It is not a general proxy.
//! No token inspection, TLS termination, system proxy, driver or elevation.
use std::{io, time::Duration};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::RngCore;
use reqwest::{Client, ClientBuilder, Proxy};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::{TcpListener, TcpStream}, task::{JoinHandle, JoinSet}};

const TARGET: &str = "discord.com:443";
const PROBE: &str = "https://discord.com/api/v9/gateway";
const PROBE_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_HEADER: usize = 8192;
const MAX_TUNNELS: usize = 8;
const TUNNEL_LIFETIME: Duration = Duration::from_secs(180);

pub(crate) struct Recovery {
    pub(crate) client: Client,
    listener: JoinHandle<()>,
}
impl Drop for Recovery {
    fn drop(&mut self) { self.listener.abort(); }
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict { Allowed, AuthRequired, Denied }

fn same_secret(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

fn check_header(bytes: &[u8], authorization: &str) -> Verdict {
    if bytes.len() > MAX_HEADER || !bytes.ends_with(b"\r\n\r\n") { return Verdict::Denied; }
    let Ok(header) = std::str::from_utf8(bytes) else { return Verdict::Denied };
    let mut lines = header[..header.len()-4].split("\r\n");
    if lines.next() != Some("CONNECT discord.com:443 HTTP/1.1") { return Verdict::Denied; }
    let mut auth = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { return Verdict::Denied };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Verdict::Denied;
        }
        let value = value.trim_matches([' ', '\t']);
        if value.bytes().any(|b| b < 32 && b != b'\t' || b == 127) {
            return Verdict::Denied;
        }
        if name.eq_ignore_ascii_case("proxy-authorization") {
            if auth.replace(value).is_some() { return Verdict::Denied; }
        }
        if name.eq_ignore_ascii_case("transfer-encoding") ||
            (name.eq_ignore_ascii_case("content-length") && value != "0") {
            return Verdict::Denied;
        }
    }
    if auth.is_some_and(|a| same_secret(a.as_bytes(), authorization.as_bytes())) {
        Verdict::Allowed
    } else {
        Verdict::AuthRequired
    }
}

async fn read_header(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(1024);
    let mut buffer = [0; 1024];
    loop {
        let room = (MAX_HEADER - bytes.len()).min(buffer.len());
        if room == 0 { return Err(io::Error::other("CONNECT header too large")); }
        let n = stream.read(&mut buffer[..room]).await?;
        if n == 0 { return Err(io::Error::other("incomplete CONNECT header")); }
        bytes.extend_from_slice(&buffer[..n]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            // The CONNECT client must wait for 200 before sending TLS.
            if end + 4 != bytes.len() { return Err(io::Error::other("unexpected CONNECT body")); }
            return Ok(bytes);
        }
    }
}

async fn serve(mut client: TcpStream, authorization: String) -> io::Result<()> {
    let header = tokio::time::timeout(PROBE_TIMEOUT, read_header(&mut client)).await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    match check_header(&header, &authorization) {
        Verdict::AuthRequired => {
            client.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"DIsRust\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await?;
            return Ok(());
        }
        Verdict::Denied => {
            client.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await?;
            return Ok(());
        }
        Verdict::Allowed => {}
    }
    // Never use a client-supplied hostname or port to dial.
    let mut remote = tokio::time::timeout(PROBE_TIMEOUT, TcpStream::connect(TARGET)).await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    remote.set_nodelay(true)?;
    client.set_nodelay(true)?;
    client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
    tokio::time::timeout(PROBE_TIMEOUT, crate::gateway_transport::reframe_initial(&mut client, &mut remote))
        .await.map_err(|_| io::ErrorKind::TimedOut)??;
    tokio::io::copy_bidirectional(&mut client, &mut remote).await?;
    Ok(())
}

async fn start(builder: ClientBuilder) -> anyhow::Result<Recovery> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let mut random = [0u8; 32];
    rand::rngs::OsRng.try_fill_bytes(&mut random)
        .map_err(|_| anyhow::anyhow!("could not generate recovery capability"))?;
    let secret = STANDARD.encode(random);
    let authorization = format!("Basic {}", STANDARD.encode(format!("disrust:{secret}")));
    let proxy = Proxy::https(format!("http://{}", listener.local_addr()?))?
        .basic_auth("disrust", &secret);
    let client = builder.no_proxy().proxy(proxy)
        .pool_idle_timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(2).build()?;
    let listener = tokio::spawn(async move {
        let mut jobs = JoinSet::new();
        loop {
            tokio::select! {
                pair = listener.accept(), if jobs.len() < MAX_TUNNELS => {
                    let Ok((socket, peer)) = pair else { break };
                    if !peer.ip().is_loopback() { continue; }
                    let authorization = authorization.clone();
                    jobs.spawn(async move {
                        let _ = tokio::time::timeout(TUNNEL_LIFETIME, serve(socket, authorization)).await;
                    });
                }
                _ = jobs.join_next(), if !jobs.is_empty() => {}
            }
        }
        // JoinSet drop aborts all child tasks if the owner disappears.
    });
    Ok(Recovery { client, listener })
}

/// Never replay an API request to choose a route. Only an unauthenticated
/// probe timeout allows the experimental transport to be tried. An HTTP
/// response (including 429/403), or any other error, is not a trigger.
pub(crate) async fn recover(direct: &Client, builder: ClientBuilder) -> Option<Recovery> {
    let error = direct.get(PROBE).timeout(PROBE_TIMEOUT).send().await.err()?;
    if !error.is_timeout() { return None; }
    let recovery = start(builder).await.ok()?;
    match recovery.client.get(PROBE).timeout(PROBE_TIMEOUT).send().await {
        Ok(response) if response.status().is_success() => {
            log::info!("http: unauthenticated probe recovered using experimental scoped REST transport");
            Some(recovery)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const AUTH: &str = "Basic YWJj";
    fn header(target: &str, value: &str) -> Vec<u8> {
        format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\nProxy-Authorization: {value}\r\n\r\n").into_bytes()
    }

    #[test]
    fn exact_authority_and_secret_required() {
        assert_eq!(check_header(&header(TARGET, AUTH), AUTH), Verdict::Allowed);
        assert_eq!(check_header(&header(TARGET, "Basic bad"), AUTH), Verdict::AuthRequired);
        assert_eq!(check_header(b"CONNECT discord.com:443 HTTP/1.1\r\n\r\n", AUTH), Verdict::AuthRequired);
        for bad in ["discord.com:80", "discord.com.evil:443", "discord.com@evil:443", "127.0.0.1:443", "cdn.discordapp.com:443"] {
            assert_eq!(check_header(&header(bad, AUTH), AUTH), Verdict::Denied);
        }
    }

    #[test]
    fn malformed_or_ambiguous_headers_rejected() {
        for value in [
            "GET https://discord.com/ HTTP/1.1\r\n\r\n",
            "CONNECT discord.com:443 HTTP/1.1\r\nProxy-Authorization: Basic YWJj\r\nProxy-Authorization: Basic YWJj\r\n\r\n",
            "CONNECT discord.com:443 HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
            "CONNECT discord.com:443 HTTP/1.1\r\nContent-Length: 1\r\n\r\n",
        ] {
            assert_eq!(check_header(value.as_bytes(), AUTH), Verdict::Denied);
        }
    }

    #[tokio::test]
    async fn unauthorized_connection_never_dials_upstream() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            serve(socket, AUTH.into()).await.unwrap();
        });
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(&header(TARGET, "Basic bad")).await.unwrap();
        let mut response = Vec::new();
        tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut response)).await.unwrap().unwrap();
        assert!(response.starts_with(b"HTTP/1.1 407"));
        worker.await.unwrap();
    }

    #[tokio::test]
    async fn reqwest_sends_connect_capability_without_api_token() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = Proxy::https(format!("http://{}", listener.local_addr().unwrap())).unwrap()
            .basic_auth("disrust", "synthetic");
        let client = Client::builder().no_proxy().proxy(proxy).timeout(Duration::from_secs(2)).build().unwrap();
        let worker = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let header = read_header(&mut socket).await.unwrap();
            let expected = format!("Basic {}", STANDARD.encode("disrust:synthetic"));
            assert_eq!(check_header(&header, &expected), Verdict::Allowed);
            assert!(!header.windows(b"fake-api-token".len()).any(|x| x == b"fake-api-token"));
            socket.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        });
        assert!(client.get(PROBE).header("Authorization", "fake-api-token").send().await.is_err());
        worker.await.unwrap();
    }
}
