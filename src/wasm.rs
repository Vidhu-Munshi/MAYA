// Zero-dependency WebAssembly ABI exports for playground/index.html.
// Build with: rustup target add wasm32-unknown-unknown
//             cargo build --release --target wasm32-unknown-unknown
use std::cell::RefCell;

use crate::{run_source_with_output, translate_error_hi, RuntimeConfig};

thread_local! {
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn maya_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn maya_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        drop(Vec::from_raw_parts(ptr, 0, len));
    }
}

#[no_mangle]
pub unsafe extern "C" fn maya_run(ptr: *const u8, len: usize) -> u32 {
    let bytes = if ptr.is_null() || len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(ptr, len)
    };
    let source = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(err) => {
            set_result(format!("invalid UTF-8: {err}"));
            return 1;
        }
    };
    let (mut output, result) = run_source_with_output(source, &RuntimeConfig::default());
    let status = match result {
        Ok(()) => 0,
        Err(err) => {
            if !output.is_empty() && !output.ends_with('\n') {
                output.push('\n');
            }
            if source
                .chars()
                .any(|c| ('\u{0900}'..='\u{097F}').contains(&c))
            {
                output.push_str(&format!("{err}\n{}", translate_error_hi(&err)));
            } else {
                output.push_str(&err);
            }
            1
        }
    };
    set_result(output);
    status
}

#[no_mangle]
pub extern "C" fn maya_result_ptr() -> *const u8 {
    RESULT.with(|cell| cell.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn maya_result_len() -> usize {
    RESULT.with(|cell| cell.borrow().len())
}

fn set_result(text: String) {
    RESULT.with(|cell| {
        *cell.borrow_mut() = text.into_bytes();
    });
}
