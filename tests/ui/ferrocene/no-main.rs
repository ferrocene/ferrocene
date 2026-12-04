//@ check-pass
//@ check-stdout

#![no_main]

use std::ffi::{c_char, c_int};

#[unsafe(no_mangle)]
fn main(_argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: this argument is always set
    let program_name_cstr = unsafe { argv.read() };
    // SAFETY: pointer is known to point into a null-terminated string
    let retcode = unsafe { puts(program_name_cstr) };
    let exit_code = if retcode > 0 { 0 } else { 101 };
    exit_code
}

unsafe extern "C" {
    fn puts(s: *const c_char) -> c_int;
}
