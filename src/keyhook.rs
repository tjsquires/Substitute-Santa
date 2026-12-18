//! JAWS and the arrow keys (Windows only). Copied from Pick Me Up (rust/src/keyhook.rs); the comments below talk about its car, but the keys work the same here: the arrows fly and walk.
//!
//! JAWS binds the arrows to its own reading scripts in every program: its keyboard
//! hook swallows the press, runs the script, and re-sends the key as a tap about
//! four times a second, still arriving after the finger lifts. Hearken turns those
//! taps back into a hold, but the gas and brake lag, and the car keeps going after
//! you let go (a tester on JAWS, 2026-12-13).
//!
//! The fix audio games have used for twenty years (BGT, then NVGT, from Universal
//! Speech): our own low-level keyboard hook, installed after JAWS's, so Windows asks
//! ours first. For a game key it returns 0 without passing the key down the hook
//! chain: the key still reaches the game window, as a real press and a real release,
//! and JAWS never sees it. JAWS keeps its own keys: Insert and Caps Lock (and every
//! key while one is held, so JAWS commands work), Num Lock, Control (stop speech) and
//! Shift.
//!
//! Only while JAWS is running (its `jhookldr.exe`) and our window has the focus. The
//! hook lives on its own thread with its own message loop, so a slow frame can never
//! hold up the keyboard (Windows drops a hook that's slow to answer). It's put back
//! in front whenever we get the focus again or JAWS restarts.

/// Start watching for JAWS. Safe to call once at startup; does nothing off Windows.
pub fn start() {
    #[cfg(windows)]
    imp::start();
}

/// Whether our hook is in front of JAWS right now.
pub fn active() -> bool {
    #[cfg(windows)]
    return imp::HOOK.load(std::sync::atomic::Ordering::Relaxed) != 0;
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CAPITAL, VK_INSERT, VK_LCONTROL,
        VK_LSHIFT, VK_NUMLOCK, VK_RCONTROL, VK_RSHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, SetTimer,
        SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_UP, MSG,
        WH_KEYBOARD_LL, WM_TIMER,
    };

    /// The installed hook (0 = none).
    pub static HOOK: AtomicIsize = AtomicIsize::new(0);
    /// JAWS's hook loader's process id (0 = JAWS isn't running).
    static JAWS: AtomicU32 = AtomicU32::new(0);
    static INSERT: AtomicBool = AtomicBool::new(false);
    static CAPS: AtomicBool = AtomicBool::new(false);
    /// How often the hook thread looks at the focus, and (every so many looks) for JAWS.
    const TICK_MS: u32 = 100;
    const JAWS_EVERY: u32 = 5;

    pub fn start() {
        let _ = std::thread::Builder::new().name("jaws-keyhook".into()).spawn(run);
    }

    fn run() {
        unsafe {
            SetTimer(std::ptr::null_mut(), 0, TICK_MS, None);
            let mut msg: MSG = std::mem::zeroed();
            let mut ticks = 0u32;
            let mut was_focused = false;
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_TIMER {
                    if ticks.is_multiple_of(JAWS_EVERY) {
                        let pid = jaws_pid();
                        let before = JAWS.swap(pid, Relaxed);
                        if pid != before && HOOK.load(Relaxed) != 0 {
                            // JAWS restarted: its new hook went in front of ours
                            unhook();
                        }
                    }
                    ticks = ticks.wrapping_add(1);
                    let focused = our_window_focused();
                    let want = focused && JAWS.load(Relaxed) != 0;
                    let hooked = HOOK.load(Relaxed) != 0;
                    if want && (!hooked || !was_focused) {
                        unhook();
                        hook();
                    } else if !want && hooked {
                        unhook();
                    }
                    was_focused = focused;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            unhook();
        }
    }

    unsafe fn hook() {
        let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc), GetModuleHandleW(std::ptr::null()), 0);
        HOOK.store(h as isize, Relaxed);
        if !h.is_null() {
            // JAWS may have seen an Insert go down and not up (NVGT does the same)
            insert_up();
        }
    }

    unsafe fn unhook() {
        let h = HOOK.swap(0, Relaxed);
        if h != 0 {
            UnhookWindowsHookEx(h as _);
        }
        INSERT.store(false, Relaxed);
        CAPS.store(false, Relaxed);
    }

    unsafe fn insert_up() {
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: VK_INSERT, wScan: 0, dwFlags: KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 },
            },
        };
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }

    unsafe fn our_window_focused() -> bool {
        let w = GetForegroundWindow();
        if w.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        pid == GetCurrentProcessId()
    }

    /// JAWS's hook loader's process id, or 0.
    unsafe fn jaws_pid() -> u32 {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return 0;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = 0;
        let mut ok = Process32FirstW(snap, &mut entry) != 0;
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case("jhookldr.exe") {
                found = entry.th32ProcessID;
                break;
            }
            ok = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
        found
    }

    unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let next = || CallNextHookEx(HOOK.load(Relaxed) as _, code, wparam, lparam);
        if code != HC_ACTION as i32 || JAWS.load(Relaxed) == 0 || !our_window_focused() {
            return next();
        }
        let k = &*(lparam as *const KBDLLHOOKSTRUCT);
        let down = k.flags & LLKHF_UP == 0;
        let vk = k.vkCode as u16;
        match vk {
            VK_INSERT => {
                INSERT.store(down, Relaxed);
                next()
            }
            VK_CAPITAL => {
                CAPS.store(down, Relaxed);
                next()
            }
            VK_NUMLOCK | VK_LCONTROL | VK_RCONTROL | VK_LSHIFT | VK_RSHIFT => next(),
            // a JAWS command (JAWS key held): all JAWS's
            _ if INSERT.load(Relaxed) || CAPS.load(Relaxed) => next(),
            // the game's: straight to our window, JAWS never sees it
            _ => 0,
        }
    }
}
