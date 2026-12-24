//@ needs-asm-support

use std::arch::naked_asm;

#[track_caller] //~ ERROR [E0736]
//~^ ERROR `#[track_caller]` can only be used with the Rust ABI
#[unsafe(naked)]
extern "C" fn f() {
    unsafe {
        naked_asm!("");
    }
}

struct S;

impl S {
    #[track_caller] //~ ERROR [E0736]
    //~^ ERROR `#[track_caller]` can only be used with the Rust ABI
    #[unsafe(naked)]
    extern "C" fn g() {
        unsafe {
            naked_asm!("");
        }
    }
}

fn main() {}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_qcb1n9c0e5hz
// Functions

// ferrocene-annotations: fls_sd6rumpeb355
// Attribute naked
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.naked.track_caller
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
