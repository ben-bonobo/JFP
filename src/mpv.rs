//! Minimal, safe wrapper around the libmpv client API, loaded at run time.
use serde_json::{Map, Value};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::sync::OnceLock;

type Handle = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
union NodeU {
    string: *mut c_char,
    flag: c_int,
    int64: i64,
    double: f64,
    list: *mut NodeList,
    ba: *mut ByteArray,
}
#[repr(C)]
struct Node {
    u: NodeU,
    format: c_int,
}
#[repr(C)]
struct NodeList {
    num: c_int,
    values: *mut Node,
    keys: *mut *mut c_char,
}
#[repr(C)]
struct ByteArray {
    data: *mut c_void,
    size: usize,
}
#[repr(C)]
struct RawEvent {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
    entry: i64,
}
#[repr(C)]
struct RawMessage {
    num: c_int,
    args: *const *const c_char,
}
#[repr(C)]
struct RawProp {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct RawLog {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    n: c_int,
}
#[repr(C)]
struct RawHook {
    name: *const c_char,
    id: u64,
}

const FMT_NONE: c_int = 0;
const FMT_STRING: c_int = 1;
const FMT_FLAG: c_int = 3;
const FMT_INT64: c_int = 4;
const FMT_DOUBLE: c_int = 5;
const FMT_NODE: c_int = 6;
const FMT_ARRAY: c_int = 7;
const FMT_MAP: c_int = 8;
const FMT_BYTES: c_int = 9;

macro_rules! api {
    ($($name:ident: fn($($t:ty),*) $(-> $r:ty)?;)*) => {
        struct Api { $($name: unsafe extern "C" fn($($t),*) $(-> $r)?,)* _lib: libloading::Library }
        impl Api {
            unsafe fn load(lib: libloading::Library) -> Result<Api, String> {
                $(let $name = *lib
                    .get::<unsafe extern "C" fn($($t),*) $(-> $r)?>(concat!("mpv_", stringify!($name), "\0").as_bytes())
                    .map_err(|e| e.to_string())?;)*
                Ok(Api { $($name,)* _lib: lib })
            }
        }
    };
}
api! {
    create: fn() -> Handle;
    initialize: fn(Handle) -> c_int;
    terminate_destroy: fn(Handle);
    set_option_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    set_property_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    get_property: fn(Handle, *const c_char, c_int, *mut c_void) -> c_int;
    observe_property: fn(Handle, u64, *const c_char, c_int) -> c_int;
    command: fn(Handle, *const *const c_char) -> c_int;
    command_ret: fn(Handle, *const *const c_char, *mut Node) -> c_int;
    wait_event: fn(Handle, f64) -> *mut RawEvent;
    wakeup: fn(Handle);
    request_log_messages: fn(Handle, *const c_char) -> c_int;
    hook_add: fn(Handle, u64, *const c_char, c_int) -> c_int;
    hook_continue: fn(Handle, u64) -> c_int;
    error_string: fn(c_int) -> *const c_char;
    free_node_contents: fn(*mut Node);
}

static API: OnceLock<Api> = OnceLock::new();

/// Load libmpv from `path`. Must succeed once before any `Mpv::new`.
pub fn load(path: &Path) -> Result<(), String> {
    if API.get().is_some() {
        return Ok(());
    }
    // SAFETY: the caller passes the engine JFP shipped or the system libmpv.
    let api = unsafe {
        #[cfg(windows)]
        let lib: libloading::Library = {
            use libloading::os::windows as w;
            let flags = if path.is_absolute() {
                w::LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | w::LOAD_LIBRARY_SEARCH_SYSTEM32
            } else {
                w::LOAD_LIBRARY_SEARCH_SYSTEM32
            };
            w::Library::load_with_flags(path, flags).map_err(|e| e.to_string())?.into()
        };
        #[cfg(not(windows))]
        let lib = libloading::Library::new(path).map_err(|e| e.to_string())?;
        Api::load(lib)?
    };
    let _ = API.set(api);
    Ok(())
}

fn api() -> &'static Api {
    API.get().expect("engine loaded")
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}
/// SAFETY: `p` is null or a NUL-terminated string that lives for the call.
unsafe fn s(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}
/// SAFETY: `n` is a node filled in by libmpv.
unsafe fn value(n: &Node) -> Value {
    match n.format {
        FMT_STRING => s(n.u.string).into(),
        FMT_FLAG => (n.u.flag != 0).into(),
        FMT_INT64 => n.u.int64.into(),
        FMT_DOUBLE => n.u.double.into(),
        FMT_ARRAY | FMT_MAP if !n.u.list.is_null() => {
            let l = &*n.u.list;
            let num = l.num.max(0) as usize;
            if n.format == FMT_ARRAY {
                Value::Array((0..num).map(|i| value(&*l.values.add(i))).collect())
            } else {
                Value::Object((0..num).map(|i| (s(*l.keys.add(i)), value(&*l.values.add(i)))).collect::<Map<_, _>>())
            }
        }
        _ => Value::Null,
    }
}

#[derive(Debug)]
pub enum Event {
    None,
    Shutdown,
    StartFile(i64),
    FileLoaded,
    /// reason: 0 played to the end, 2 stopped, 4 could not be played
    EndFile {
        entry: i64,
        reason: i32,
    },
    Seek,
    Restart,
    Message(Vec<String>),
    Prop(String, Value),
    Hook(String, u64),
    /// Something the engine warns about.
    Log(String),
    Other,
}

/// A raw frame as returned by `screenshot-raw`: 4 bytes per pixel, B G R x.
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub stride: usize,
    pub data: Vec<u8>,
}

pub struct Mpv(Handle);
// SAFETY: every libmpv client call is documented as thread-safe; `wait_event` is only used by the owner thread.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

impl Mpv {
    /// Create and initialise a player. Options an older libmpv does not know are logged and skipped.
    pub fn new(opts: &[(&str, &str)]) -> Result<Mpv, String> {
        unsafe {
            let h = (api().create)();
            if h.is_null() {
                return Err("the playback engine could not start".into());
            }
            for (k, v) in opts {
                let r = (api().set_option_string)(h, c(k).as_ptr(), c(v).as_ptr());
                if r < 0 {
                    crate::log(&format!("option {k}={v}: {}", err(r)));
                }
            }
            let r = (api().initialize)(h);
            if r < 0 {
                (api().terminate_destroy)(h);
                return Err(err(r));
            }
            Ok(Mpv(h))
        }
    }
    pub fn cmd(&self, args: &[&str]) -> Result<(), String> {
        let owned: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        // SAFETY: NULL-terminated array of valid strings, alive for the call.
        check(unsafe { (api().command)(self.0, ptrs.as_ptr()) })
    }
    fn with_ret<T>(&self, args: &[&str], f: impl FnOnce(&Node) -> T) -> Result<T, String> {
        let owned: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let mut node = Node { u: NodeU { int64: 0 }, format: FMT_NONE };
        // SAFETY: as above; `node` is filled by libmpv and freed once read.
        unsafe {
            check((api().command_ret)(self.0, ptrs.as_ptr(), &mut node))?;
            let out = f(&node);
            (api().free_node_contents)(&mut node);
            Ok(out)
        }
    }
    pub fn cmd_ret(&self, args: &[&str]) -> Result<Value, String> {
        self.with_ret(args, |n| unsafe { value(n) })
    }
    pub fn frame(&self) -> Result<Frame, String> {
        self.with_ret(&["screenshot-raw", "video"], |n| unsafe {
            if n.format != FMT_MAP || n.u.list.is_null() {
                return Err("no frame".to_string());
            }
            let l = &*n.u.list;
            let (mut w, mut h, mut stride, mut data, mut fmt) = (0i64, 0i64, 0i64, Vec::new(), String::new());
            for i in 0..l.num.max(0) as usize {
                let v = &*l.values.add(i);
                match (s(*l.keys.add(i)).as_str(), v.format) {
                    ("w", FMT_INT64) => w = v.u.int64,
                    ("h", FMT_INT64) => h = v.u.int64,
                    ("stride", FMT_INT64) => stride = v.u.int64,
                    ("format", FMT_STRING) => fmt = s(v.u.string),
                    ("data", FMT_BYTES) => {
                        let b = &*v.u.ba;
                        data = std::slice::from_raw_parts(b.data as *const u8, b.size).to_vec();
                    }
                    _ => {}
                }
            }
            let ok = (1..=32768).contains(&w) && (1..=32768).contains(&h) && stride >= w * 4;
            if !ok || !matches!(fmt.as_str(), "bgr0" | "bgra") || data.len() < (stride * (h - 1) + w * 4) as usize {
                return Err("unexpected frame".to_string());
            }
            Ok(Frame { w: w as u32, h: h as u32, stride: stride as usize, data })
        })?
    }
    pub fn set(&self, name: &str, val: &str) -> bool {
        // SAFETY: valid strings, alive for the call.
        let r = unsafe { (api().set_property_string)(self.0, c(name).as_ptr(), c(val).as_ptr()) };
        if r < 0 {
            crate::log(&format!("set {name}={val}: {}", err(r)));
        }
        r >= 0
    }
    pub fn get(&self, name: &str) -> Value {
        let mut node = Node { u: NodeU { int64: 0 }, format: FMT_NONE };
        // SAFETY: FMT_NODE expects a Node pointer; contents are freed after conversion.
        unsafe {
            if (api().get_property)(self.0, c(name).as_ptr(), FMT_NODE, &mut node as *mut Node as *mut c_void) < 0 {
                return Value::Null;
            }
            let v = value(&node);
            (api().free_node_contents)(&mut node);
            v
        }
    }
    pub fn observe(&self, name: &str) {
        unsafe { (api().observe_property)(self.0, 0, c(name).as_ptr(), FMT_NODE) };
    }
    pub fn listen_to_warnings(&self) {
        unsafe { (api().request_log_messages)(self.0, c("warn").as_ptr()) };
    }
    pub fn hook(&self, name: &str) {
        unsafe { (api().hook_add)(self.0, 0, c(name).as_ptr(), 50) };
    }
    pub fn hook_done(&self, id: u64) {
        unsafe { (api().hook_continue)(self.0, id) };
    }
    pub fn wake(&self) {
        unsafe { (api().wakeup)(self.0) };
    }
    pub fn wait(&self, timeout: f64) -> Event {
        // SAFETY: the event and its data stay valid until the next wait_event on this handle.
        unsafe {
            let e = &*(api().wait_event)(self.0, timeout);
            match e.id {
                0 => Event::None,
                1 => Event::Shutdown,
                2 if !e.data.is_null() => {
                    let l = &*(e.data as *const RawLog);
                    Event::Log(format!("{}: {}", s(l.prefix), s(l.text).trim_end()))
                }
                6 if !e.data.is_null() => Event::StartFile(*(e.data as *const i64)),
                7 if !e.data.is_null() => {
                    let d = &*(e.data as *const RawEndFile);
                    Event::EndFile { entry: d.entry, reason: d.reason }
                }
                8 => Event::FileLoaded,
                16 if !e.data.is_null() => {
                    let m = &*(e.data as *const RawMessage);
                    Event::Message((0..m.num.max(0) as usize).map(|i| s(*m.args.add(i))).collect())
                }
                20 => Event::Seek,
                21 => Event::Restart,
                22 if !e.data.is_null() => {
                    let p = &*(e.data as *const RawProp);
                    let v = if p.format == FMT_NODE && !p.data.is_null() { value(&*(p.data as *const Node)) } else { Value::Null };
                    Event::Prop(s(p.name), v)
                }
                25 if !e.data.is_null() => {
                    let h = &*(e.data as *const RawHook);
                    Event::Hook(s(h.name), h.id)
                }
                _ => Event::Other,
            }
        }
    }
}
impl Drop for Mpv {
    fn drop(&mut self) {
        unsafe { (api().terminate_destroy)(self.0) }
    }
}
fn err(code: c_int) -> String {
    unsafe { s((api().error_string)(code)) }
}
fn check(code: c_int) -> Result<(), String> {
    if code < 0 {
        Err(err(code))
    } else {
        Ok(())
    }
}
