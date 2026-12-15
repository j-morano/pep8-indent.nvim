//! PEP8 compatible Python indentation for Neovim.
//!
//! `lua/pep8_indent.lua` calls [`pep8_indent`] through LuaJIT's FFI.

mod indent;
mod lexer;

use indent::{Indenter, Options};
use std::ffi::{c_char, c_int};

/// Tells Neovim to keep the current indent.
const KEEP: c_int = -1;

/// Returns the indent for line `lnum` (1-based) of `text`, which only has to
/// reach one line past it. Negative: keep the current indent.
///
/// # Safety
///
/// `text` must point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn pep8_indent(
    text: *const c_char,
    len: usize,
    lnum: c_int,
    shiftwidth: c_int,
    tabstop: c_int,
    multiline_string: c_int,
    hang_closing: bool,
) -> c_int {
    let text = std::slice::from_raw_parts(text.cast::<u8>(), len);
    let options = Options {
        shiftwidth: shiftwidth.max(1),
        tabstop: tabstop.max(1),
        multiline_string,
        hang_closing,
    };
    // A panic must not take down the editor.
    std::panic::catch_unwind(|| {
        let lnum = usize::try_from(lnum).ok()?;
        Some(Indenter::new(text, lnum, options)?.indent_for_line())
    })
    .ok()
    .flatten()
    .unwrap_or(KEEP)
}
