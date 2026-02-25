use serde::Serialize;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use vim_headless_core::{Engine, InputEvent};

pub use vim_headless_core::{EditOperation, Mode};

pub struct EngineHandle {
    engine: Engine,
}

#[unsafe(no_mangle)]
pub extern "C" fn rymi_engine_new() -> *mut EngineHandle {
    Box::into_raw(Box::new(EngineHandle {
        engine: Engine::default(),
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_engine_free(handle: *mut EngineHandle) {
    if handle.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(handle));
    }
}

#[derive(Serialize)]
struct ErrorMessage<'a> {
    error: &'a str,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_engine_apply_json(
    handle: *mut EngineHandle,
    event_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() || event_json.is_null() {
        return to_c_string(&ErrorMessage {
            error: "null pointer",
        });
    }

    let event_json = unsafe { CStr::from_ptr(event_json) };
    let event_json = match event_json.to_str() {
        Ok(value) => value,
        Err(_) => {
            return to_c_string(&ErrorMessage {
                error: "invalid utf-8",
            });
        }
    };

    let event: InputEvent = match serde_json::from_str(event_json) {
        Ok(value) => value,
        Err(_) => {
            return to_c_string(&ErrorMessage {
                error: "invalid json",
            });
        }
    };

    let handle = unsafe { &mut *handle };
    let operations = handle.engine.apply(event);
    to_c_string(&operations)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_string_free(value: *mut c_char) {
    if value.is_null() {
        return;
    }
    unsafe {
        drop(CString::from_raw(value));
    }
}

fn to_c_string<T: Serialize>(value: &T) -> *mut c_char {
    let serialized = match serde_json::to_string(value) {
        Ok(result) => result,
        Err(_) => String::from("{\"error\":\"serialization failure\"}"),
    };

    match CString::new(serialized) {
        Ok(value) => value.into_raw(),
        Err(_) => match CString::new("{\"error\":\"nul byte\"}") {
            Ok(value) => value.into_raw(),
            Err(_) => std::ptr::null_mut(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{rymi_engine_apply_json, rymi_engine_free, rymi_engine_new, rymi_string_free};
    use std::ffi::{CStr, CString};

    fn apply_json(handle: *mut super::EngineHandle, json: &str) -> String {
        let input = CString::new(json).expect("json must not contain nul");
        let output = unsafe { rymi_engine_apply_json(handle, input.as_ptr()) };
        assert!(!output.is_null(), "ffi output pointer must not be null");
        let result = unsafe { CStr::from_ptr(output) }
            .to_str()
            .expect("ffi output must be utf-8")
            .to_string();
        unsafe { rymi_string_free(output) };
        result
    }

    #[test]
    fn ffi_set_text_and_escape_reports_normal_mode() {
        let handle = rymi_engine_new();
        assert!(!handle.is_null(), "engine handle must be created");

        let set_text = apply_json(handle, r#"{"type":"set_text","text":"abc","cursor":3}"#);
        assert!(
            set_text.contains("\"type\":\"set_cursor\""),
            "set_text should produce set_cursor op"
        );

        let escape = apply_json(
            handle,
            r#"{"type":"key_press","key":"escape","shift":false,"control":false,"option":false,"command":false}"#,
        );
        assert!(
            escape.contains("\"type\":\"set_mode\""),
            "escape should emit set_mode"
        );
        assert!(
            escape.contains("\"mode\":\"normal\""),
            "escape should switch to normal mode"
        );

        unsafe { rymi_engine_free(handle) };
    }

    #[test]
    fn ffi_invalid_json_returns_error_payload() {
        let handle = rymi_engine_new();
        assert!(!handle.is_null(), "engine handle must be created");

        let result = apply_json(handle, "not-json");
        assert!(
            result.contains("\"error\":\"invalid json\""),
            "invalid json should return invalid json error"
        );

        unsafe { rymi_engine_free(handle) };
    }
}
