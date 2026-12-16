//! Regression test for <https://github.com/rust-lang/rust/issues/92174>.
//!
//! The index from `enumerate()` over a slice is never greater than the slice
//! length, so the assertion and its panic must be removed.

// Ferrocene changes:
// Added revisions to account for facade targets, which fail on opt-level 2 and 3
//@ revisions: facade other
//@[facade] compile-flags: -Copt-level=1
//@[other]  compile-flags: -Copt-level=3
//@[other]  ignore-ferrocene.facade
// Ferrocene changes:
// LLVM does not eliminate the assertion at opt-level=3 on certified QNX targets.
//@[other] ignore-aarch64-certified-nto-qnx710
//@[other] ignore-aarch64-certified-qnx
//@[other] ignore-x86_64-pc.certified-nto-qnx710
//@[other] ignore-x86_64-pc.certified-qnx
//@ ignore-wasm32 LLVM does not remove the assertion on wasm32

#![crate_type = "lib"]

// CHECK-LABEL: @enumerate_index_le_len
#[no_mangle]
pub fn enumerate_index_le_len(v: &[u32]) {
    // CHECK-NOT: panic
    // CHECK-NOT: br {{.*}}
    // CHECK: ret void
    for (i, _) in v.iter().enumerate() {
        assert!(i <= v.len());
    }
}
