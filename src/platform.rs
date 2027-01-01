//! Everything that differs between Windows and the rest: languages, one running copy, install, screens.
use interprocess::local_socket::{prelude::*, GenericFilePath, ListenerOptions, Stream};
use std::io::{BufRead, BufReader, Read, Write};

/// The name of the channel a second JFP uses to hand its file to the first.
fn channel() -> std::io::Result<interprocess::local_socket::Name<'static>> {
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").unwrap_or_default();
        let user: String = user.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        format!(r"\\.\pipe\jfp-{user}").to_fs_name::<GenericFilePath>()
    }
    #[cfg(not(windows))]
    {
        let dir = crate::paths::data();
        std::fs::create_dir_all(&dir).ok();
        dir.join("jfp.sock").to_fs_name::<GenericFilePath>()
    }
}

/// Pass `target` (a path, an address, or nothing) to a running JFP. True when one answered.
pub fn hand_over(target: &str) -> bool {
    let Ok(name) = channel() else { return false };
    let Ok(mut s) = Stream::connect(name) else { return false };
    #[cfg(windows)]
    // SAFETY: lets the running copy bring its window to the front.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
        AllowSetForegroundWindow(ASFW_ANY);
    }
    s.write_all(format!("open {}\n", target.replace('\n', " ")).as_bytes()).is_ok()
}

/// Listen for files from later launches. The only thing this channel can do is open media.
pub fn listen(on_open: impl Fn(String) + Send + 'static) {
    let Ok(name) = channel() else { return };
    #[cfg(not(windows))]
    std::fs::remove_file(crate::paths::data().join("jfp.sock")).ok();
    std::thread::spawn(move || {
        // Right after an update the old copy may still be closing.
        let mut tries = (0..20).filter_map(|_| {
            ListenerOptions::new()
                .name(name.clone())
                .create_sync()
                .map_err(|_| std::thread::sleep(std::time::Duration::from_millis(250)))
                .ok()
        });
        let Some(l) = tries.next() else { return };
        for c in l.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(c.take(64 * 1024)).read_line(&mut line).is_ok() {
                if let Some(t) = line.strip_prefix("open ") {
                    on_open(t.trim_end_matches('\n').to_string());
                }
            }
        }
    });
}

/// Subtitle languages to start with: the languages this person types in, then English.
pub fn languages() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |tag: &str| {
        if let Some(c) = crate::subs::lang_code(tag) {
            if !out.iter().any(|o| o == c) {
                out.push(c.into());
            }
        }
    };
    #[cfg(windows)]
    // SAFETY: buffers are sized as the API asks.
    unsafe {
        use windows_sys::Win32::Globalization::{GetUserDefaultLocaleName, LCIDToLocaleName};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList;
        let mut name = [0u16; 85];
        let n = GetUserDefaultLocaleName(name.as_mut_ptr(), 85);
        add(&String::from_utf16_lossy(&name[..(n - 1).max(0) as usize]));
        let mut kb = [std::ptr::null_mut(); 16];
        let k = GetKeyboardLayoutList(16, kb.as_mut_ptr());
        for h in &kb[..k.clamp(0, 16) as usize] {
            let n = LCIDToLocaleName(*h as usize as u32 & 0xFFFF, name.as_mut_ptr(), 85, 0);
            add(&String::from_utf16_lossy(&name[..(n - 1).max(0) as usize]));
        }
    }
    #[cfg(not(windows))]
    add(&std::env::var("LANG").unwrap_or_default());
    out.retain(|l| l != "en");
    out.push("en".into());
    out
}

/// Number of displays.
pub fn screens() -> usize {
    #[cfg(windows)]
    return win::monitors().len();
    #[cfg(not(windows))]
    1
}
#[cfg(windows)]
pub use win::{front, move_to, open_page, register, registered, show_error, stamp_version, unregister};
#[cfg(not(windows))]
mod other {
    pub fn front(_hwnd: i64) {}
    pub fn move_to(_hwnd: i64, _screen: usize) {}
    pub fn open_page(_address: &str) {}
    pub fn register() -> Result<String, String> {
        Err("File types are registered on Windows only.".into())
    }
    pub fn unregister() -> Result<(), String> {
        register().map(|_| ())
    }
    pub fn stamp_version() {}
    pub fn show_error(msg: &str) {
        eprintln!("{msg}");
    }
}
#[cfg(not(windows))]
pub use other::*;

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use winreg::{enums::*, RegKey};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    pub fn show_error(msg: &str) {
        // SAFETY: NUL-terminated strings, alive for the call.
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(msg).as_ptr(), wide("JFP").as_ptr(), MB_ICONERROR) };
    }
    /// Open a web page in the browser, or Windows' page for default players. Nothing else gets through.
    pub fn open_page(address: &str) {
        let plain = address.bytes().all(|b| b.is_ascii_graphic() && !b"\"'<>|^`".contains(&b));
        if !plain || !(address.starts_with("https://") || address.starts_with("ms-settings:defaultapps")) {
            return;
        }
        std::process::Command::new("explorer.exe").arg(address).spawn().ok();
    }
    pub fn monitors() -> Vec<RECT> {
        unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> i32 {
            (*(out as *mut Vec<RECT>)).push(*r);
            1
        }
        let mut v: Vec<RECT> = Vec::new();
        // SAFETY: the callback only runs during this call, while `v` is alive.
        unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut v as *mut _ as LPARAM) };
        v.sort_by_key(|r| (r.left, r.top));
        v
    }
    pub fn front(hwnd: i64) {
        let h = hwnd as HWND;
        // SAFETY: a stale handle makes these calls fail, nothing more.
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }
    /// Move the (windowed) player to the middle of another display.
    pub fn move_to(hwnd: i64, screen: usize) {
        let Some(r) = monitors().get(screen).copied() else { return };
        let (w, h) = ((r.right - r.left) * 2 / 3, (r.bottom - r.top) * 2 / 3);
        // SAFETY: as above.
        unsafe { SetWindowPos(hwnd as HWND, std::ptr::null_mut(), r.left + w / 4, r.top + h / 4, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    /// Where a type's previous default is kept.
    const BEFORE: &str = "JFP.before";

    /// Tell Windows what JFP can open, for this user only: "Open with", the folder menu, default apps.
    pub fn register() -> Result<String, String> {
        let e = |e: std::io::Error| e.to_string();
        let exe = std::env::current_exe().map_err(e)?;
        let path = exe.display().to_string();
        let (open, icon) = (format!("\"{path}\" \"%1\""), format!("\"{path}\",0"));
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let put = |key: &str, name: &str, val: &str| hkcu.create_subkey(key).and_then(|(k, _)| k.set_value(name, &val)).map_err(e);

        put(r"Software\Classes\JFP.Media", "", "Media file")?;
        put(r"Software\Classes\JFP.Media\DefaultIcon", "", &icon)?;
        put(r"Software\Classes\JFP.Media\shell\open\command", "", &open)?;
        put(r"Software\Classes\Applications\JFP.exe\shell\open\command", "", &open)?;
        put(r"Software\JFP\Capabilities", "ApplicationName", "JFP")?;
        put(r"Software\JFP\Capabilities", "ApplicationDescription", "Just F* Play. Opens full screen and plays everything.")?;
        for x in crate::media::all_exts() {
            put(&format!(r"Software\Classes\.{x}\OpenWithProgids"), "JFP.Media", "")?;
            put(r"Software\JFP\Capabilities\FileAssociations", &format!(".{x}"), "JFP.Media")?;
            put(r"Software\Classes\Applications\JFP.exe\SupportedTypes", &format!(".{x}"), "")?;
            // The default for types Windows has no protected choice for. What was there before is kept for `unregister`.
            if !crate::media::SHARED_EXTS.contains(&x) {
                let key = format!(r"Software\Classes\.{x}");
                let old: String = hkcu.open_subkey(&key).and_then(|k| k.get_value("")).unwrap_or_default();
                if old != "JFP.Media" {
                    put(&key, BEFORE, &old)?;
                    put(&key, "", "JFP.Media")?;
                }
            }
        }
        put(r"Software\RegisteredApplications", "JFP", r"Software\JFP\Capabilities")?;
        for k in [r"Software\Classes\Directory\shell\JFP", r"Software\Classes\Drive\shell\JFP"] {
            put(k, "", "Play with JFP")?;
            put(k, "Icon", &icon)?;
            put(&format!(r"{k}\command"), "", &open)?;
        }
        // SAFETY: tells Explorer that file types changed; takes no data.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
        Ok(path)
    }

    pub fn unregister() -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for k in [
            r"Software\Classes\JFP.Media",
            r"Software\Classes\Applications\JFP.exe",
            r"Software\Classes\Directory\shell\JFP",
            r"Software\Classes\Drive\shell\JFP",
            r"Software\JFP",
        ] {
            hkcu.delete_subkey_all(k).ok();
        }
        for x in crate::media::all_exts() {
            if let Ok(k) = hkcu.open_subkey_with_flags(format!(r"Software\Classes\.{x}\OpenWithProgids"), KEY_SET_VALUE) {
                k.delete_value("JFP.Media").ok();
            }
            if let Ok(k) = hkcu.open_subkey_with_flags(format!(r"Software\Classes\.{x}"), KEY_READ | KEY_WRITE) {
                if k.get_value::<String, _>("").is_ok_and(|v| v == "JFP.Media") {
                    match k.get_value::<String, _>(BEFORE) {
                        Ok(old) if !old.is_empty() => k.set_value("", &old).ok(),
                        _ => k.delete_value("").ok(),
                    };
                }
                k.delete_value(BEFORE).ok();
            }
        }
        if let Ok(k) = hkcu.open_subkey_with_flags(r"Software\RegisteredApplications", KEY_SET_VALUE) {
            k.delete_value("JFP").ok();
        }
        // SAFETY: as in `register`.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
        Ok(())
    }
    pub fn registered() -> bool {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Classes\JFP.Media\shell\open\command");
        let cmd: String = key.and_then(|k| k.get_value("")).unwrap_or_default();
        std::env::current_exe().is_ok_and(|e| cmd.starts_with(&format!("\"{}\"", e.display())))
    }
    /// After an in-app update, keep the version shown in Windows' app list correct.
    pub fn stamp_version() {
        const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\JFP_is1";
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, KEY_READ | KEY_WRITE) {
            let dir: String = k.get_value("InstallLocation").unwrap_or_default();
            if !dir.is_empty() && std::env::current_exe().is_ok_and(|e| e.starts_with(&dir)) {
                k.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION")).ok();
            }
        }
    }
}
