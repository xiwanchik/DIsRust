//! Windows-only laboratory example, never used by the production login view.
//! Two independent WebView2 environments and two refusing loopback proxies.
//! No upstream relay, TLS interception, real login, driver or elevation.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream, SocketAddr};
    use std::num::NonZeroIsize;
    use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
    use std::time::{Duration, Instant};
    use std::path::PathBuf;
    use wry::{WebContext, WebViewBuilder, ProxyConfig, ProxyEndpoint};
    use wry::raw_window_handle::{HasWindowHandle, WindowHandle, Win32WindowHandle, RawWindowHandle, HandleError};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    struct Window(HWND);
    impl HasWindowHandle for Window {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let raw = Win32WindowHandle::new(NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?);
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(raw)) })
        }
    }
    impl Drop for Window {
        fn drop(&mut self) { unsafe { DestroyWindow(self.0); } }
    }
    fn window() -> std::io::Result<Window> {
        let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = "DIsRust isolation lab".encode_utf16().chain(Some(0)).collect();
        let hwnd = unsafe {
            CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT, CW_USEDEFAULT, 480, 320, std::ptr::null_mut(),
                std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
        };
        if hwnd.is_null() { return Err(std::io::Error::last_os_error()); }
        Ok(Window(hwnd))
    }

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            // Runtime can still be releasing browser files after view drop.
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    struct RefusingProxy {
        addr: SocketAddr,
        hits: Arc<Mutex<[usize; 2]>>,
        stop: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }
    impl RefusingProxy {
        fn new() -> std::io::Result<Self> {
            let listener = TcpListener::bind("127.0.0.1:0")?;
            listener.set_nonblocking(true)?;
            let addr = listener.local_addr()?;
            let hits = Arc::new(Mutex::new([0usize; 2]));
            let stop = Arc::new(AtomicBool::new(false));
            let (h, s) = (hits.clone(), stop.clone());
            let thread = std::thread::spawn(move || {
                while !s.load(Ordering::Acquire) {
                    let (mut client, _) = match listener.accept() {
                        Ok(pair) => pair,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(10)); continue;
                        }
                        Err(_) => break,
                    };
                    let _ = client.set_read_timeout(Some(Duration::from_millis(500)));
                    let _ = client.set_write_timeout(Some(Duration::from_millis(500)));
                    let deadline = Instant::now()+Duration::from_secs(1);
                    let mut request = Vec::new();
                    let mut buf = [0u8; 1024];
                    while request.len() < 8192 && Instant::now() < deadline {
                        match client.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => request.extend_from_slice(&buf[..n]),
                        }
                        if request.windows(4).any(|w| w == b"\r\n\r\n") { break; }
                    }
                    // Count only exact synthetic CONNECT destinations. Never log
                    // or forward background browser requests.
                    let first = request.split(|&b| b == b'\n').next().unwrap_or(&[]);
                    for (i, target) in [b"CONNECT disrust-a.invalid:443 HTTP/1.1\r".as_slice(),
                        b"CONNECT disrust-b.invalid:443 HTTP/1.1\r".as_slice()].iter().enumerate() {
                        if first == *target { h.lock().unwrap()[i] += 1; }
                    }
                    let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                }
            });
            Ok(Self { addr, hits, stop, thread: Some(thread) })
        }
        fn config(&self) -> ProxyConfig {
            ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.addr.port().to_string() })
        }
        fn counts(&self) -> [usize; 2] { *self.hits.lock().unwrap() }
    }
    impl Drop for RefusingProxy {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(thread) = self.thread.take() { let _ = thread.join(); }
        }
    }

    // Separate profile folders are required by WebView2 when browser args differ.
    let folder = Temp(std::env::temp_dir().join(format!("disrust-webview-lab-{}-{:016x}", std::process::id(), rand::random::<u64>())));
    std::fs::create_dir(&folder.0)?;
    let a = RefusingProxy::new()?;
    let b = RefusingProxy::new()?;
    let mut context_a = WebContext::new(Some(folder.0.join("a")));
    let mut context_b = WebContext::new(Some(folder.0.join("b")));
    let window_a = window()?;
    let window_b = window()?;
    let view_a = WebViewBuilder::new_with_web_context(&mut context_a)
        .with_incognito(true).with_devtools(false).with_proxy_config(a.config())
        .with_url("https://disrust-a.invalid/").build_as_child(&window_a)?;
    let view_b = WebViewBuilder::new_with_web_context(&mut context_b)
        .with_incognito(true).with_devtools(false).with_proxy_config(b.config())
        .with_url("https://disrust-b.invalid/").build_as_child(&window_b)?;

    // A native connection to an unrelated loopback listener must remain direct.
    let direct = TcpListener::bind("127.0.0.1:0")?;
    let direct_addr = direct.local_addr()?;
    let _direct_stream = TcpStream::connect_timeout(&direct_addr, Duration::from_secs(2))?;
    let (_direct_peer, _) = direct.accept()?;
    let deadline = Instant::now()+Duration::from_secs(25);
    let mut both_at = None;
    loop {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let (x, y) = (a.counts(), b.counts());
        if x[1] != 0 || y[0] != 0 { return Err("WebView proxy cross-routing detected".into()); }
        if x[0] > 0 && y[1] > 0 {
            let first = *both_at.get_or_insert_with(Instant::now);
            if first.elapsed() >= Duration::from_secs(2) {
                println!("PASS separate WebView2 proxies: A={x:?}, B={y:?}; unrelated native TCP direct");
                break;
            }
        }
        if Instant::now() >= deadline {
            return Err(format!("WebView2 routing not demonstrated: A={x:?}, B={y:?}").into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(view_b);
    drop(view_a);
    Ok(())
}
