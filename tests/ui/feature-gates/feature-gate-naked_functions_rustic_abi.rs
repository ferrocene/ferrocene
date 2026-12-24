//@ needs-asm-support
//@ only-x86_64

#![feature(rust_cold_cc)]

use std::arch::naked_asm;

#[unsafe(naked)]
pub unsafe fn rust_implicit() {
    //~^ ERROR `#[naked]` is currently unstable on `extern "Rust"` functions
    naked_asm!("ret");
}

#[unsafe(naked)]
pub unsafe extern "Rust" fn rust_explicit() {
    //~^ ERROR `#[naked]` is currently unstable on `extern "Rust"` functions
    naked_asm!("ret");
}

#[unsafe(naked)]
pub unsafe extern "rust-cold" fn rust_cold() {
    //~^ ERROR `#[naked]` is currently unstable on `extern "rust-cold"` functions
    naked_asm!("ret");
}

fn main() {}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_sd6rumpeb355
// Attribute naked
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.naked.abi
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
