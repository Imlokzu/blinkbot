//! Minimal dynamically loaded libmpv client/render ABI. No link-time mpv dependency.
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;

use libloading::Library;
use serde_json::Value;

#[repr(C)]
#[derive(Clone, Copy)]
pub union NodeData {
    pub string: *mut c_char,
    pub flag: c_int,
    pub integer: i64,
    pub double: f64,
    pub list: *mut NodeList,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Node {
    pub data: NodeData,
    pub format: c_int,
}
#[repr(C)]
pub struct NodeList {
    pub num: c_int,
    pub values: *mut Node,
    pub keys: *mut *mut c_char,
}
#[repr(C)]
pub struct Event {
    pub id: c_int,
    pub error: c_int,
    pub userdata: u64,
    pub data: *mut c_void,
}
#[repr(C)]
pub struct Property {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}
#[repr(C)]
pub struct EndFile {
    pub reason: c_int,
    pub error: c_int,
}
#[repr(C)]
pub struct RenderParam {
    pub kind: c_int,
    pub data: *mut c_void,
}
pub type UpdateCallback = Option<unsafe extern "C" fn(*mut c_void)>;

pub struct Api {
    pub create: unsafe extern "C" fn() -> *mut c_void,
    pub initialize: unsafe extern "C" fn(*mut c_void) -> c_int,
    pub terminate: unsafe extern "C" fn(*mut c_void),
    pub option: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    pub command: unsafe extern "C" fn(*mut c_void, *mut Node, *mut Node) -> c_int,
    pub set_property: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
    pub observe: unsafe extern "C" fn(*mut c_void, u64, *const c_char, c_int) -> c_int,
    pub wait: unsafe extern "C" fn(*mut c_void, f64) -> *mut Event,
    pub error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    pub render_create:
        unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut RenderParam) -> c_int,
    pub render_callback: unsafe extern "C" fn(*mut c_void, UpdateCallback, *mut c_void),
    pub render_update: unsafe extern "C" fn(*mut c_void) -> u64,
    pub render: unsafe extern "C" fn(*mut c_void, *mut RenderParam) -> c_int,
    pub render_free: unsafe extern "C" fn(*mut c_void),
    // Must outlive every copied function pointer and mpv object.
    _library: Library,
}

pub fn library_candidates() -> Vec<PathBuf> {
    if let Some(path) = std::env::var_os("BLINK_LIBMPV") {
        return vec![path.into()];
    }
    #[cfg(target_os = "macos")]
    let paths = [
        "/opt/homebrew/lib/libmpv.dylib",
        "/usr/local/lib/libmpv.dylib",
        "libmpv.dylib",
    ];
    #[cfg(not(target_os = "macos"))]
    let paths = ["libmpv.so.2", "libmpv.so.1", "libmpv.so"];
    paths.into_iter().map(PathBuf::from).collect()
}

impl Api {
    pub fn load(paths: &[PathBuf]) -> Result<(Self, PathBuf), String> {
        let mut failures = Vec::new();
        for path in paths {
            // SAFETY: symbols are the stable C client/render API from mpv/client.h
            // and mpv/render.h; the Library is retained for their entire lifetime.
            let result = unsafe { Self::load_one(path) };
            match result {
                Ok(api) => return Ok((api, path.clone())),
                Err(e) => failures.push(format!("{}: {e}", path.display())),
            }
        }
        Err(format!(
            "mpv missing: libmpv software renderer could not be loaded; install libmpv ({}). No external player will be opened",
            failures.join("; ")
        ))
    }

    unsafe fn load_one(path: &std::path::Path) -> Result<Self, String> {
        let library = unsafe { Library::new(path) }.map_err(|e| e.to_string())?;
        macro_rules! symbol {
            ($name:literal) => {
                unsafe {
                    *library
                        .get(concat!($name, "\0").as_bytes())
                        .map_err(|e| e.to_string())?
                }
            };
        }
        Ok(Self {
            create: symbol!("mpv_create"),
            initialize: symbol!("mpv_initialize"),
            terminate: symbol!("mpv_terminate_destroy"),
            option: symbol!("mpv_set_option_string"),
            command: symbol!("mpv_command_node"),
            observe: symbol!("mpv_observe_property"),
            set_property: symbol!("mpv_set_property"),
            wait: symbol!("mpv_wait_event"),
            error_string: symbol!("mpv_error_string"),
            render_create: symbol!("mpv_render_context_create"),
            render_callback: symbol!("mpv_render_context_set_update_callback"),
            render_update: symbol!("mpv_render_context_update"),
            render: symbol!("mpv_render_context_render"),
            render_free: symbol!("mpv_render_context_free"),
            _library: library,
        })
    }

    pub fn check(&self, code: c_int) -> Result<(), String> {
        if code >= 0 {
            Ok(())
        } else {
            // SAFETY: mpv_error_string returns a permanent NUL-terminated string.
            Err(format!(
                "mpv playback: {}",
                unsafe { CStr::from_ptr((self.error_string)(code)) }.to_string_lossy()
            ))
        }
    }
}

/// Owns every pointee until the synchronous command has copied its arguments.
#[derive(Default)]
pub struct Arguments {
    strings: Vec<CString>,
    lists: Vec<Box<NodeList>>,
    values: Vec<Vec<Node>>,
    keys: Vec<Vec<*mut c_char>>,
}
impl Arguments {
    fn string(&mut self, text: &str) -> Result<*mut c_char, String> {
        let s =
            CString::new(text).map_err(|_| "mpv playback: NUL in command argument".to_owned())?;
        let ptr = s.as_ptr().cast_mut();
        self.strings.push(s);
        Ok(ptr)
    }
    pub fn node(&mut self, value: &Value) -> Result<Node, String> {
        let (format, data) = match value {
            Value::Null => (0, NodeData { integer: 0 }),
            Value::Bool(v) => (
                3,
                NodeData {
                    flag: i32::from(*v),
                },
            ),
            Value::Number(v) => match v.as_i64() {
                Some(v) => (4, NodeData { integer: v }),
                None => (
                    5,
                    NodeData {
                        double: v.as_f64().unwrap_or_default(),
                    },
                ),
            },
            Value::String(s) => (
                1,
                NodeData {
                    string: self.string(s)?,
                },
            ),
            Value::Array(_) | Value::Object(_) => {
                let mut values = Vec::new();
                let mut keys = Vec::new();
                match value {
                    Value::Array(items) => {
                        for item in items {
                            values.push(self.node(item)?);
                        }
                    }
                    Value::Object(items) => {
                        for (key, item) in items {
                            keys.push(self.string(key)?);
                            values.push(self.node(item)?);
                        }
                    }
                    _ => unreachable!(),
                }
                let mut list = Box::new(NodeList {
                    num: values.len() as c_int,
                    values: values.as_mut_ptr(),
                    keys: keys.as_mut_ptr(),
                });
                let ptr = &mut *list as *mut NodeList;
                self.values.push(values);
                self.keys.push(keys);
                self.lists.push(list);
                (if value.is_array() { 7 } else { 8 }, NodeData { list: ptr })
            }
        };
        Ok(Node { data, format })
    }
}
