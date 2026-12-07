//! Read-only Windows TCP ownership diagnostic. Never a packet authorization
//! source: snapshots race with connection and process lifetime.
#![cfg(windows)]
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::io;

#[link(name = "iphlpapi")]
extern "system" {
    fn GetExtendedTcpTable(table: *mut std::ffi::c_void, size: *mut u32, order: i32,
        family: u32, class: u32, reserved: u32) -> u32;
}

#[repr(C)]
#[derive(Default)]
struct FileTime { low: u32, high: u32 }

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
    fn GetProcessTimes(process: *mut std::ffi::c_void, creation: *mut FileTime,
        exit: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn WaitForSingleObject(handle: *mut std::ffi::c_void, milliseconds: u32) -> u32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}

struct ProcessHandle {
    raw: *mut std::ffi::c_void,
    pid: u32,
}

impl Drop for ProcessHandle {
    fn drop(&mut self) { unsafe { CloseHandle(self.raw); } }
}

impl ProcessHandle {
    fn open(pid: u32) -> io::Result<Self> {
        // QUERY_LIMITED_INFORMATION | SYNCHRONIZE, not all-access.
        let raw = unsafe { OpenProcess(0x1000 | 0x00100000, 0, pid) };
        if raw.is_null() { return Err(io::Error::last_os_error()); }
        Ok(Self { raw, pid })
    }

    fn alive(&self) -> bool {
        unsafe { WaitForSingleObject(self.raw, 0) == 258 }
    }

    fn creation(&self) -> io::Result<u64> {
        let (mut creation, mut exit, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
        if unsafe { GetProcessTimes(self.raw, &mut creation, &mut exit, &mut kernel, &mut user) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((u64::from(creation.high) << 32) | u64::from(creation.low))
    }
}

const AF_INET: u32 = 2;
const AF_INET6: u32 = 23;
const OWNER_PID_CONNECTIONS: u32 = 4;
const INSUFFICIENT_BUFFER: u32 = 122;
const MAX_TABLE: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
struct Row {
    local: SocketAddr,
    remote: SocketAddr,
    pid: u32,
    state: u32,
}

fn dword(row: &[u8], offset: usize) -> u32 {
    u32::from_ne_bytes(row[offset..offset+4].try_into().unwrap())
}

fn port(row: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes(row[offset..offset+2].try_into().unwrap())
}

fn parse(data: &[u8], family: u32) -> io::Result<Vec<Row>> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "invalid TCP ownership table");
    let width = match family { AF_INET => 24, AF_INET6 => 56, _ => return Err(bad()) };
    if data.len() < 4 { return Err(bad()); }
    let count = dword(data, 0) as usize;
    let end = count.checked_mul(width).and_then(|n| n.checked_add(4)).filter(|n| *n <= data.len()).ok_or_else(bad)?;
    Ok(data[4..end].chunks_exact(width).map(|row| {
        if family == AF_INET {
            let addr = |i: usize, p| SocketAddr::new(IpAddr::V4(Ipv4Addr::from(<[u8;4]>::try_from(&row[i..i+4]).unwrap())), p);
            Row { local: addr(4, port(row, 8)), remote: addr(12, port(row, 16)), pid: dword(row, 20), state: dword(row, 0) }
        } else {
            let addr = |i: usize, p| SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::from(<[u8;16]>::try_from(&row[i..i+16]).unwrap()), p, 0, dword(row, i+16)));
            Row { local: addr(0, port(row, 20)), remote: addr(24, port(row, 44)), pid: dword(row, 52), state: dword(row, 48) }
        }
    }).collect())
}

fn snapshot(family: u32) -> io::Result<Vec<Row>> {
    let mut size = 0u32;
    let rc = unsafe { GetExtendedTcpTable(std::ptr::null_mut(), &mut size, 0, family, OWNER_PID_CONNECTIONS, 0) };
    if rc != INSUFFICIENT_BUFFER && rc != 0 { return Err(io::Error::from_raw_os_error(rc as i32)); }
    for _ in 0..4 {
        if size as usize > MAX_TABLE || size < 4 { return Err(io::Error::new(io::ErrorKind::InvalidData, "TCP table size out of bounds")); }
        // DWORD-aligned buffer; read bytes only after a successful call.
        let mut buffer = vec![0u32; (size as usize).div_ceil(4)];
        let capacity = buffer.len()*4;
        let rc = unsafe { GetExtendedTcpTable(buffer.as_mut_ptr().cast(), &mut size, 0, family, OWNER_PID_CONNECTIONS, 0) };
        if rc == INSUFFICIENT_BUFFER { continue; }
        if rc != 0 { return Err(io::Error::from_raw_os_error(rc as i32)); }
        if size as usize > capacity { return Err(io::Error::new(io::ErrorKind::InvalidData, "TCP table exceeds buffer")); }
        let bytes = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), size as usize) };
        return parse(bytes, family);
    }
    Err(io::Error::new(io::ErrorKind::WouldBlock, "TCP table changed repeatedly"))
}

fn main() -> io::Result<()> {
    use std::net::{TcpListener, TcpStream};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    use std::io::Read;
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--child") {
        let mut stream = TcpStream::connect(&args[2])?;
        stream.set_read_timeout(Some(Duration::from_secs(15)))?;
        let mut stop = [0u8];
        stream.read_exact(&mut stop)?;
        return Ok(());
    }

    struct Child(std::process::Child);
    impl Drop for Child {
        fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); }
    }

    for (family, host) in [(AF_INET, "127.0.0.1:0"), (AF_INET6, "[::1]:0")] {
        let listener = TcpListener::bind(host)?;
        listener.set_nonblocking(true)?;
        let dest = listener.local_addr()?;
        let own = TcpStream::connect(dest)?;
        // Keep both ends alive until the snapshot checks finish.
        let deadline = Instant::now()+Duration::from_secs(5);
        let (_own_peer, _) = loop {
            match listener.accept() {
                Ok(pair) => break pair,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => return Err(e),
            }
        };
        let mut child = Child(Command::new(std::env::current_exe()?).arg("--child").arg(dest.to_string()).stdin(Stdio::null()).spawn()?);
        let deadline = Instant::now()+Duration::from_secs(10);
        let (mut foreign_peer, foreign_addr) = loop {
            match listener.accept() {
                Ok(pair) => break pair,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => return Err(e),
            }
        };
        let own_addr = own.local_addr()?;
        let root_pid = std::process::id();
        let other_pid = child.0.id();
        let root = ProcessHandle::open(root_pid)?;
        let other = ProcessHandle::open(other_pid)?;
        let root_creation = root.creation()?;
        let other_creation = other.creation()?;
        if root.pid == other.pid || root_creation == 0 || other_creation == 0 {
            return Err(io::Error::other("invalid process identity"));
        }
        let deadline = Instant::now()+Duration::from_secs(5);
        let started = Instant::now();
        let mut attempts = 0;
        loop {
            attempts += 1;
            let rows = snapshot(family)?;
            let owns = |addr, pid| {
                let found: Vec<_> = rows.iter().filter(|r| r.local == addr && r.remote == dest && r.state == 5).collect();
                found.len() == 1 && found[0].pid == pid
            };
            if !root.alive() || !other.alive() {
                return Err(io::Error::other("synthetic process exited before observation"));
            }
            if owns(own_addr, root_pid) && owns(foreign_addr, other_pid) && !owns(foreign_addr, root_pid)
                && root.creation()? == root_creation && other.creation()? == other_creation {
                println!("PASS family={family} distinct live process identities, same destination, attempts={attempts} elapsed_us={}", started.elapsed().as_micros());
                break;
            }
            if Instant::now() >= deadline { return Err(io::Error::new(io::ErrorKind::TimedOut, "ownership mismatch")); }
            std::thread::sleep(Duration::from_millis(20));
        }
        // No real credentials or traffic outside loopback; release our child.
        use std::io::Write;
        foreign_peer.write_all(&[1])?;
        if !child.0.wait()?.success() { return Err(io::Error::other("child failed")); }
        if other.alive() || other.creation()? != other_creation {
            return Err(io::Error::other("held process handle did not retain exited identity"));
        }
        println!("PASS family={family} exited process handle detected");
        drop(own);
    }
    Ok(())
}
