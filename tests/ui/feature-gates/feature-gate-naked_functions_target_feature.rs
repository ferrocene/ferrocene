//@ needs-asm-support
//@ only-x86_64

use std::arch::naked_asm;

#[unsafe(naked)]
#[target_feature(enable = "avx2")]
//~^ ERROR: `#[target_feature(/* ... */)]` is currently unstable on `#[naked]` functions
extern "C" fn naked() {
    unsafe { naked_asm!("") }
}

fn main() {}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_sd6rumpeb355
// Attribute naked
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.naked.target_feature
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
