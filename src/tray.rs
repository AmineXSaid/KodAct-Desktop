//! KodAct in the Windows notification area (the tray). The icon is there
//! while KodAct runs; its tooltip says how many chats need you. A click
//! brings the window forward; its menu has Show KodAct and Quit KodAct.
//! Closing the window (Settings > General, "Keep running in the tray")
//! hides it instead of quitting, so chats keep working; quitting is from
//! the tray's menu or Ctrl+Q.
//!
//! The icon lives on a thread of its own with a hidden window to receive
//! the shell's messages; what the user picks comes back to the UI thread
//! over a channel (`Event`). Other systems have no tray here: `start`
//! returns None and the window closes as before.

/// What the tray asks of the app (only Windows has a tray to ask).
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Show,
    Quit,
}

pub use imp::{hidden, hide, remove, set_tip, show, start};

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::OnceLock;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, IsIconic, LoadImageW,
        PostMessageW, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, ShowWindow,
        TrackPopupMenu, TranslateMessage, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, MF_SEPARATOR,
        MF_STRING, MSG, SM_CXSMICON, SM_CYSMICON, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN,
        TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CONTEXTMENU, WM_LBUTTONUP, WM_NULL,
        WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPED,
    };

    use super::Event;

    /// The shell's messages about the icon.
    const WM_TRAY: u32 = WM_APP + 1;
    /// From the UI thread: the tooltip changed (`TIP` holds it).
    const WM_TIP: u32 = WM_APP + 2;
    const ID: u32 = 1;
    const CMD_SHOW: usize = 1;
    const CMD_QUIT: usize = 2;

    /// The tray's hidden window (0 until it exists).
    static TRAY: AtomicIsize = AtomicIsize::new(0);
    /// The main window is hidden in the tray.
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    static EVENTS: OnceLock<async_channel::Sender<Event>> = OnceLock::new();
    static TIP: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    /// "TaskbarCreated": Explorer restarted, the icon must be added again.
    static RECREATED: OnceLock<u32> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn data(hwnd: HWND) -> NOTIFYICONDATAW {
        // SAFETY: plain C data; all-zero is a valid empty value.
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = hwnd;
        d.uID = ID;
        d
    }

    fn tip_into(d: &mut NOTIFYICONDATAW) {
        let tip = TIP.lock().map(|t| t.clone()).unwrap_or_default();
        let w: Vec<u16> = tip.encode_utf16().take(d.szTip.len() - 1).collect();
        d.szTip[..w.len()].copy_from_slice(&w);
        d.szTip[w.len()] = 0;
        d.uFlags |= NIF_TIP;
    }

    fn icon() -> HICON {
        // SAFETY: resource 1 is KodAct's icon (assets/kodact.rc), loaded at
        // the small-icon size so the tray shows it crisp.
        unsafe {
            LoadImageW(
                GetModuleHandleW(std::ptr::null()),
                1 as _,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_DEFAULTCOLOR,
            ) as HICON
        }
    }

    fn add(hwnd: HWND) {
        let mut d = data(hwnd);
        d.uFlags = NIF_ICON | NIF_MESSAGE;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = icon();
        tip_into(&mut d);
        // SAFETY: `d` is a filled NOTIFYICONDATAW for our window.
        unsafe { Shell_NotifyIconW(NIM_ADD, &d) };
    }

    fn send(e: Event) {
        if let Some(tx) = EVENTS.get() {
            let _ = tx.try_send(e);
        }
    }

    fn menu(hwnd: HWND) {
        // SAFETY: a popup menu made, shown and destroyed on this thread;
        // the foreground dance lets it close when you click elsewhere.
        unsafe {
            let m = CreatePopupMenu();
            if m.is_null() {
                return;
            }
            let show = wide("Show KodAct");
            let quit = wide("Quit KodAct");
            AppendMenuW(m, MF_STRING, CMD_SHOW, show.as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(m, MF_STRING, CMD_QUIT, quit.as_ptr());
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                p.x,
                p.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(m);
            match cmd as usize {
                CMD_SHOW => send(Event::Show),
                CMD_QUIT => send(Event::Quit),
                _ => {}
            }
        }
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TRAY => match (lp & 0xffff) as u32 {
                WM_LBUTTONUP => send(Event::Show),
                WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
                _ => {}
            },
            WM_TIP => {
                let mut d = data(hwnd);
                tip_into(&mut d);
                // SAFETY: as in `add`.
                unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
            }
            m if Some(&m) == RECREATED.get() => add(hwnd),
            // SAFETY: the default handling for everything else.
            _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
        0
    }

    /// Put KodAct's icon in the tray; what it asks for comes on the channel.
    /// Once per process.
    pub fn start() -> Option<async_channel::Receiver<Event>> {
        let (tx, rx) = async_channel::unbounded();
        EVENTS.set(tx).ok()?;
        if let Ok(mut t) = TIP.lock() {
            *t = crate::notify::tray_tip(0);
        }
        std::thread::Builder::new()
            .name("kodact-tray".into())
            .spawn(|| {
                // SAFETY: a window class and a never-shown window owned by
                // this thread, which pumps their messages until the app ends.
                unsafe {
                    let inst = GetModuleHandleW(std::ptr::null());
                    let class = wide("KodActTray");
                    let wc = WNDCLASSW {
                        style: 0,
                        lpfnWndProc: Some(proc),
                        cbClsExtra: 0,
                        cbWndExtra: 0,
                        hInstance: inst,
                        hIcon: std::ptr::null_mut(),
                        hCursor: std::ptr::null_mut(),
                        hbrBackground: std::ptr::null_mut(),
                        lpszMenuName: std::ptr::null(),
                        lpszClassName: class.as_ptr(),
                    };
                    RegisterClassW(&wc);
                    let _ = RECREATED.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
                    let title = wide("KodAct tray");
                    let hwnd = CreateWindowExW(
                        0,
                        class.as_ptr(),
                        title.as_ptr(),
                        WS_OVERLAPPED,
                        0,
                        0,
                        0,
                        0,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        inst,
                        std::ptr::null(),
                    );
                    if hwnd.is_null() {
                        return;
                    }
                    TRAY.store(hwnd as isize, Ordering::SeqCst);
                    add(hwnd);
                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            })
            .ok()?;
        Some(rx)
    }

    /// The tooltip, e.g. "KodAct: 2 chats need you".
    pub fn set_tip(tip: String) {
        if let Ok(mut t) = TIP.lock() {
            if *t == tip {
                return;
            }
            *t = tip;
        }
        let h = TRAY.load(Ordering::SeqCst);
        if h != 0 {
            // SAFETY: posting to our own tray window, which outlives the app's UI.
            unsafe { PostMessageW(h as HWND, WM_TIP, 0, 0) };
        }
    }

    /// Take the icon out of the tray (on quit: else it lingers until hovered).
    pub fn remove() {
        let h = TRAY.load(Ordering::SeqCst);
        if h != 0 {
            let d = data(h as HWND);
            // SAFETY: as in `add`.
            unsafe { Shell_NotifyIconW(NIM_DELETE, &d) };
        }
    }

    fn hwnd_of(window: &gpui::Window) -> Option<HWND> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
            _ => None,
        }
    }

    /// The main window into the tray (only while the tray is there).
    pub fn hide(window: &gpui::Window) -> bool {
        if TRAY.load(Ordering::SeqCst) == 0 {
            return false;
        }
        let Some(h) = hwnd_of(window) else { return false };
        // SAFETY: the app's own top-level window.
        unsafe { ShowWindow(h, SW_HIDE) };
        HIDDEN.store(true, Ordering::SeqCst);
        true
    }

    /// The main window back from the tray, or up from the taskbar, in front.
    pub fn show(window: &gpui::Window) {
        if let Some(h) = hwnd_of(window) {
            // SAFETY: the app's own top-level window.
            unsafe {
                ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
                SetForegroundWindow(h);
            }
        }
        HIDDEN.store(false, Ordering::SeqCst);
    }

    /// The main window is in the tray.
    pub fn hidden() -> bool {
        HIDDEN.load(Ordering::SeqCst)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Event;

    pub fn start() -> Option<async_channel::Receiver<Event>> {
        None
    }
    pub fn set_tip(_: String) {}
    pub fn remove() {}
    pub fn hide(_: &gpui::Window) -> bool {
        false
    }
    pub fn show(window: &gpui::Window) {
        window.activate_window();
    }
    pub fn hidden() -> bool {
        false
    }
}
