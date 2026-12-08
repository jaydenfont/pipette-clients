//! The Cactus C API, as far as this tool calls it. All FFI is here.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::NonNull;

use crate::engine::Engine;

/// More than Cactus can produce: a token covers at least one byte of the text,
/// and its byte fallback spells one as at most this many.
const MAX_TOKENS_PER_BYTE: usize = 3;
/// Room in a reply for everything but the generated token ids.
const REPLY_BASE_BYTES: usize = 4096;
/// One `u32` id and its comma.
const REPLY_BYTES_PER_TOKEN: usize = 12;

// Note, Cactus actually *does* have Rust bindings already. However, they aren't
// packaged into a crate (so we'd have to copy them by source anyways) and don't
// expose the `cactus_benchmark_tokens` function that we are using here.
unsafe extern "C" {
    fn cactus_init(
        model_path: *const c_char,
        corpus_dir: *const c_char,
        cache_index: bool,
    ) -> *mut c_void;
    fn cactus_destroy(model: *mut c_void);
    fn cactus_get_last_error() -> *const c_char;
    fn cactus_tokenize(
        model: *mut c_void,
        text: *const c_char,
        token_buffer: *mut u32,
        token_buffer_len: usize,
        out_token_len: *mut usize,
    ) -> c_int;
    fn cactus_benchmark_tokens(
        model: *mut c_void,
        prompt_tokens: *const u32,
        prompt_token_len: usize,
        decode_token_len: usize,
        response_buffer: *mut c_char,
        buffer_size: usize,
    ) -> c_int;
}

/// A loaded model. One thread at a time: the raw handle makes it `!Send`.
pub struct Model(NonNull<c_void>);

impl Model {
    pub fn load(dir: &Path) -> anyhow::Result<Self> {
        let path = CString::new(dir.as_os_str().as_bytes())?;
        // SAFETY: `path` is NUL-terminated and outlives the call; a null corpus is allowed.
        let handle = unsafe { cactus_init(path.as_ptr(), std::ptr::null(), false) };
        NonNull::new(handle)
            .map(Self)
            .ok_or_else(|| last_error("load the model"))
    }
}

impl Engine for Model {
    /// Calls Cactus once. This runs inside the timed window, and asking for the
    /// count first would tokenize the whole text a second time.
    fn tokenize(&self, text: &str) -> anyhow::Result<Vec<u32>> {
        let mut ids = vec![0u32; text.len() * MAX_TOKENS_PER_BYTE + 1];
        let text = CString::new(text)?;
        let mut len = 0usize;
        // SAFETY: `ids` has room for the `ids.len()` entries passed with it; the
        // count is written to `len`.
        let status = unsafe {
            cactus_tokenize(
                self.0.as_ptr(),
                text.as_ptr(),
                ids.as_mut_ptr(),
                ids.len(),
                &raw mut len,
            )
        };
        if status != 0 {
            return Err(last_error("tokenize"));
        }
        ids.truncate(len);
        Ok(ids)
    }

    fn benchmark_tokens(&mut self, prompt: &[u32], decode_tokens: usize) -> anyhow::Result<String> {
        let mut reply = vec![0u8; REPLY_BASE_BYTES + decode_tokens * REPLY_BYTES_PER_TOKEN];
        // SAFETY: both buffers are passed with their own lengths.
        let status = unsafe {
            cactus_benchmark_tokens(
                self.0.as_ptr(),
                prompt.as_ptr(),
                prompt.len(),
                decode_tokens,
                reply.as_mut_ptr().cast(),
                reply.len(),
            )
        };
        if status < 0 {
            return Err(last_error("generate"));
        }
        Ok(CStr::from_bytes_until_nul(&reply)?.to_str()?.to_owned())
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        // SAFETY: the handle came from `cactus_init` and is destroyed only here.
        unsafe { cactus_destroy(self.0.as_ptr()) };
    }
}

/// The error of the call that just failed, naming what it was doing.
fn last_error(doing: &str) -> anyhow::Error {
    // SAFETY: takes no arguments.
    let message = unsafe { cactus_get_last_error() };
    if message.is_null() {
        return anyhow::anyhow!("Cactus could not {doing} and gave no message");
    }
    // SAFETY: a non-null result is a NUL-terminated string owned by Cactus.
    let message = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    anyhow::anyhow!("Cactus could not {doing}: {message}")
}
