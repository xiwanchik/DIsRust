//! Experimental application-scoped byte transport, no driver or system proxy.
//! Only the first plaintext TLS record can be reframed. TLS handshake payload
//! is preserved; certificates and encryption remain the endpoints' business.
//! This executable's CLI is deliberately restricted to a synthetic loopback
//! target, not a production proxy.
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

const MAX_PLAINTEXT: usize = 16_384;
const LAB_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode { Direct, Reframe }

fn write_initial<W: Write>(header: [u8; 5], payload: &[u8], mode: Mode, out: &mut W) -> io::Result<bool> {
    let len = u16::from_be_bytes([header[3], header[4]]) as usize;
    if len != payload.len() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "record length mismatch"));
    }
    // Initial ClientHello only, never encrypted records or subsequent messages.
    // Unknown/short/non-handshake records are forwarded unmodified.
    let split = mode == Mode::Reframe && header[0] == 22 && header[1] == 3
        && (1..=3).contains(&header[2]) && payload.len() >= 8
        && payload.len() <= MAX_PLAINTEXT && payload[0] == 1;
    if !split {
        out.write_all(&header)?;
        out.write_all(payload)?;
        return Ok(false);
    }
    let cut = payload.len() / 2;
    for part in [&payload[..cut], &payload[cut..]] {
        let n = (part.len() as u16).to_be_bytes();
        out.write_all(&[header[0], header[1], header[2], n[0], n[1]])?;
        out.write_all(part)?;
    }
    Ok(true)
}

fn initial<R: Read, W: Write>(input: &mut R, out: &mut W, mode: Mode) -> io::Result<bool> {
    if mode == Mode::Direct {
        return Ok(false);
    }
    let mut header = [0; 5];
    input.read_exact(&mut header)?;
    let len = u16::from_be_bytes([header[3], header[4]]) as usize;
    if header[0] != 22 || header[1] != 3 || !(1..=3).contains(&header[2]) || len > MAX_PLAINTEXT {
        // Do not buffer unrecognized or oversized records.
        out.write_all(&header)?;
        return Ok(false);
    }
    let mut payload = vec![0; len];
    input.read_exact(&mut payload)?;
    write_initial(header, &payload, mode, out)
}

fn relay(client: TcpStream, server: TcpStream, mode: Mode) -> io::Result<bool> {
    relay_bounded(client, server, mode, Duration::from_secs(20))
}

// Windows shutdown on a cloned socket did not wake the blocking read in CI.
// Short OS timeouts plus a shared absolute deadline bound both copy workers.
struct Bounded {
    socket: TcpStream,
    deadline: std::time::Instant,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl Bounded {
    fn check(&self) -> io::Result<()> {
        if std::time::Instant::now() >= self.deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "relay lifetime exceeded"));
        }
        if self.cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "relay cancelled"));
        }
        Ok(())
    }
}
fn transient(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted)
}
impl Read for Bounded {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            self.check()?;
            match self.socket.read(buf) {
                Err(e) if transient(&e) => continue,
                result => return result,
            }
        }
    }
}
impl Write for Bounded {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        loop {
            self.check()?;
            match self.socket.write(buf) {
                Err(e) if transient(&e) => continue,
                result => return result,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> { self.check()?; self.socket.flush() }
}
fn relay_bounded(client: TcpStream, server: TcpStream, mode: Mode, lifetime: Duration) -> io::Result<bool> {
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    for s in [&client, &server] {
        s.set_read_timeout(Some(Duration::from_millis(100)))?;
        s.set_write_timeout(Some(Duration::from_millis(100)))?;
        s.set_nodelay(true)?;
    }
    let deadline = std::time::Instant::now() + lifetime;
    let cancelled = Arc::new(AtomicBool::new(false));
    let wrap = |socket| Bounded { socket, deadline, cancelled: cancelled.clone() };
    let (mut client_write, mut server_read) = (wrap(client.try_clone()?), wrap(server.try_clone()?));
    let (mut client, mut server) = (wrap(client), wrap(server));
    let response = std::thread::spawn(move || {
        let result = io::copy(&mut server_read, &mut client_write);
        let _ = client_write.socket.shutdown(Shutdown::Write);
        if result.is_err() { client_write.cancelled.store(true, Ordering::Relaxed); }
        result
    });
    let sent = (|| {
        let changed = initial(&mut client, &mut server, mode)?;
        io::copy(&mut client, &mut server)?;
        Ok(changed)
    })();
    let _ = server.socket.shutdown(Shutdown::Write);
    if sent.is_err() { cancelled.store(true, Ordering::Relaxed); }
    let received = response.join().map_err(|_| io::Error::other("relay worker panicked"))?;
    if std::time::Instant::now() >= deadline {
        return Err(io::Error::new(io::ErrorKind::TimedOut, "relay lifetime exceeded"));
    }
    received?;
    sent
}

fn main() -> io::Result<()> {
    // One session only: no open relay, no DNS, no public target or listener.
    let mut args = std::env::args().skip(1);
    let mode = match args.next().as_deref() {
        Some("direct") => Mode::Direct,
        Some("reframe") => Mode::Reframe,
        _ => return Err(io::Error::other("expected direct or reframe")),
    };
    let target: SocketAddr = args.next().ok_or_else(|| io::Error::other("expected loopback target"))?
        .parse().map_err(|_| io::Error::other("invalid target"))?;
    if args.next().is_some() || !target.ip().is_loopback() || target.port() == 0 {
        return Err(io::Error::other("only explicit nonzero loopback targets allowed"));
    }
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    println!("READY {}", listener.local_addr()?);
    io::stdout().flush()?;
    let until = std::time::Instant::now() + LAB_TIMEOUT;
    let client = loop {
        match listener.accept() {
            Ok((c, addr)) if addr.ip().is_loopback() => break c,
            Ok(_) => return Err(io::Error::other("non-loopback client")),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && std::time::Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e),
        }
    };
    drop(listener);
    let server = TcpStream::connect_timeout(&target, LAB_TIMEOUT)?;
    let changed = relay(client, server, mode)?;
    println!("DONE reframed={changed}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(kind: u8, body: &[u8]) -> Vec<u8> {
        let n = (body.len() as u16).to_be_bytes();
        [&[kind,3,1,n[0],n[1]][..],body].concat()
    }
    #[test]
    fn handshake_payload_is_preserved() {
        let body = [1,0,0,8,2,3,4,5,6,7,8,9];
        let input = record(22, &body);
        let mut out = Vec::new();
        assert!(initial(&mut input.as_slice(), &mut out, Mode::Reframe).unwrap());
        assert_eq!(out, [record(22, &body[..6]), record(22, &body[6..])].concat());
    }
    #[test]
    fn non_client_hello_is_not_rewritten() {
        let input = record(22, &[2,0,0,4,1,2,3,4]);
        let mut out = Vec::new();
        assert!(!initial(&mut input.as_slice(), &mut out, Mode::Reframe).unwrap());
        assert_eq!(out, input);
    }
    #[test]
    fn encrypted_or_large_record_header_is_forwarded_without_buffering() {
        for input in [vec![23,3,3,0,12,9], vec![22,3,3,255,255,9]] {
            let mut reader = input.as_slice();
            let mut out = Vec::new();
            assert!(!initial(&mut reader, &mut out, Mode::Reframe).unwrap());
            assert_eq!(out, &input[..5]);
            assert_eq!(reader, &[9]);
        }
    }
    #[test]
    fn truncated_record_is_rejected_without_writing() {
        let mut input = &[22,3,1,0,10,1,0][..];
        let mut out = Vec::new();
        assert!(initial(&mut input, &mut out, Mode::Reframe).is_err());
        assert!(out.is_empty());
    }
    #[test]
    fn stalled_handshake_cannot_hold_relay_forever() {
        let input = TcpListener::bind("127.0.0.1:0").unwrap();
        let _peer = TcpStream::connect(input.local_addr().unwrap()).unwrap();
        let (client, _) = input.accept().unwrap();
        let output = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = TcpStream::connect(output.local_addr().unwrap()).unwrap();
        let (_remote, _) = output.accept().unwrap();
        let started = std::time::Instant::now();
        let result = relay_bounded(client, server, Mode::Reframe, Duration::from_millis(200));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn stalled_direct_relay_is_also_bounded() {
        let input = TcpListener::bind("127.0.0.1:0").unwrap();
        let _peer = TcpStream::connect(input.local_addr().unwrap()).unwrap();
        let (client, _) = input.accept().unwrap();
        let output = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = TcpStream::connect(output.local_addr().unwrap()).unwrap();
        let (_remote, _) = output.accept().unwrap();
        let started = std::time::Instant::now();
        assert_eq!(relay_bounded(client, server, Mode::Direct, Duration::from_millis(200)).unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn direct_mode_consumes_nothing() {
        let mut input = &[1,2,3][..];
        let mut out = Vec::new();
        assert!(!initial(&mut input, &mut out, Mode::Direct).unwrap());
        assert_eq!(input, &[1,2,3]);
        assert!(out.is_empty());
    }
}
