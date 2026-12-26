//! Small, length-delimited C interface. Every host serializes requests for one
//! window on its own queue and only hands messages from the operation panel here.
use og_core::{Args, Failure, Project, Result, as_uri, display, session::Session, text};
use og_preview::Controller;
use og_storage::{Change, Workspace};
use serde_json::{Value, json};
use std::{
    fs, io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    ptr, slice,
};
mod window;
pub use window::Window;

#[repr(C)]
pub struct OGBuffer {
    pub bytes: *const u8,
    pub len: usize,
}
impl OGBuffer {
    fn encode(response: Value) -> Self {
        let bytes = serde_json::to_vec(&response)
            .expect("JSON value")
            .into_boxed_slice();
        let len = bytes.len();
        Self {
            bytes: Box::into_raw(bytes).cast(),
            len,
        }
    }
}
unsafe fn decode(bytes: *const u8, len: usize) -> Result<Value> {
    if bytes.is_null() || len == 0 || len > 32 * 1024 * 1024 {
        return Err("リクエストの長さが不正です。".into());
    }
    // SAFETY: the caller owns len readable bytes through the end of the call.
    let data = unsafe { slice::from_raw_parts(bytes, len) };
    let value: Value = serde_json::from_slice(data)?;
    if !value.is_object() {
        return Err("リクエストはオブジェクトで指定してください。".into());
    }
    Ok(value)
}

/// # Safety
/// Config must address len readable bytes for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_new(config: *const u8, len: usize) -> *mut Window {
    catch_unwind(|| {
        let input = unsafe { decode(config, len) }.ok()?;
        Some(Box::into_raw(Box::new(Window::new(&input).ok()?)))
    })
    .ok()
    .flatten()
    .unwrap_or(ptr::null_mut())
}

/// # Safety
/// The window must be live and exclusively owned during this call. The caller
/// holds len input bytes until return, then frees the result with og_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_call(window: *mut Window, request: *const u8, len: usize) -> OGBuffer {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let input = unsafe { decode(request, len) }?;
        let window = unsafe { window.as_mut() }.ok_or("ウィンドウは閉じています。")?;
        window.dispatch(&input)
    }))
    .unwrap_or_else(|_| Err(Failure::from("操作を完了できませんでした。")));
    match result {
        Ok(data) => OGBuffer::encode(json!({"ok":true,"data":data})),
        Err(e) => {
            OGBuffer::encode(json!({"ok":false,"error":e.message,"code":e.code,"result":e.result}))
        }
    }
}

/// # Safety
/// The buffer must be an unmodified and unfreed response from og_call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_free(result: OGBuffer) {
    if !result.bytes.is_null() {
        let raw = ptr::slice_from_raw_parts_mut(result.bytes.cast_mut(), result.len);
        unsafe {
            drop(Box::from_raw(raw));
        }
    }
}

/// # Safety
/// The window must be null or a live handle returned by og_new. No concurrent
/// calls may be in progress. The caller must never reuse a released handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_drop(window: *mut Window) {
    if !window.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe { drop(Box::from_raw(window)) }));
    }
}

#[cfg(test)]
mod tests;
