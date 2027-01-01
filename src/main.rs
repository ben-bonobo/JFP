//! JFP: Just F* Play. Open a file or folder and it plays, full screen, with the right subtitles.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod browse;
mod draw;
mod engine;
mod episodes;
mod info;
mod lang;
mod media;
mod mpv;
mod online;
mod pad;
mod paths;
mod platform;
mod queue;
mod store;
mod subs;
mod thumbs;
mod update;

use std::io::Write;

const HELP: &str = "JFP, a one-file media player

  JFP [file, folder or address]   play it (nothing: open the home screen)
  JFP --window [target]           start in a window instead of full screen
  JFP --register                  make JFP the player for its file types, for this user
  JFP --unregister                remove that again; your media and settings stay
  JFP --update                    install the latest release over this copy
  JFP --version
";

/// Append to JFP.log in the data folder. It never leaves the computer.
pub fn log(msg: &str) {
    let p = paths::data().join("JFP.log");
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 512 * 1024) {
        std::fs::remove_file(&p).ok();
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{} {msg}", jiff::ZonedDateTime::now().strftime("%F %T"));
    }
}
fn say(msg: &str) {
    #[cfg(windows)]
    // SAFETY: attaches to the console that started JFP, if there is one.
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
    let _ = writeln!(std::io::stdout(), "{msg}");
}
fn finish(r: Result<String, String>) -> ! {
    match r {
        Ok(m) => {
            say(&m);
            std::process::exit(0)
        }
        Err(e) => {
            log(&e);
            say(&format!("JFP: {e}"));
            std::process::exit(1)
        }
    }
}

fn main() {
    #[cfg(windows)]
    // Only load system DLLs from System32, never from the folder JFP was downloaded to.
    // SAFETY: plain flag.
    unsafe {
        use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
    std::fs::create_dir_all(paths::data()).ok();
    std::panic::set_hook(Box::new(|i| log(&format!("crash: {i}"))));

    let (mut target, mut script, mut windowed, mut restarted) = (None, None, false, false);
    let mut args = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--version" | "-V" => finish(Ok(format!("JFP {}", env!("CARGO_PKG_VERSION")))),
            "--help" | "-h" | "/?" => finish(Ok(HELP.into())),
            "--register" => finish(platform::register().map(|p| format!("Registered {p}"))),
            "--unregister" => finish(platform::unregister().map(|_| "Removed.".into())),
            // The installer runs this so the first start is instant.
            "--prepare" => finish(engine::locate().and_then(|p| mpv::load(&p).map(|_| format!("Engine ready: {}", p.display())))),
            "--update" => finish(update::check().and_then(|r| match r {
                Some(r) => update::apply(&r, |_| {}).map(|_| format!("Updated to {}", r.version)),
                None => Ok(format!("JFP {} is the latest version", env!("CARGO_PKG_VERSION"))),
            })),
            // Drives the real window from a list of steps. Used by the smoke test.
            "--script" => script = args.next(),
            "--window" => windowed = true,
            // Set when an update restarts JFP: the old copy is still closing, so don't talk to it.
            "--restarted" => {
                restarted = true;
                std::thread::sleep(std::time::Duration::from_millis(800));
            }
            _ => target = Some(a),
        }
    }
    let target = target.map(|t| if media::is_url(&t) { t } else { absolute(&t) });
    if script.is_none() && !restarted && platform::hand_over(target.as_deref().unwrap_or("")) {
        return;
    }
    if update::tidy() {
        platform::stamp_version();
    }
    let run = engine::locate().and_then(|p| mpv::load(&p)).and_then(|_| app::run(target, script, windowed));
    match run {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            log(&e);
            platform::show_error(&format!("JFP could not start: {e}"));
            std::process::exit(1)
        }
    }
}
fn absolute(p: &str) -> String {
    // Explorer passes drive roots as `D:"` because of its own quoting.
    let p = p.trim_end_matches('"');
    let p = if p.len() == 2 && p.ends_with(':') { format!("{p}\\") } else { p.to_string() };
    std::path::absolute(&p).map(|a| a.to_string_lossy().into_owned()).unwrap_or(p)
}
