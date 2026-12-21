//@ run-pass
// Test that type inference for range patterns works correctly (is bi-directional).

pub fn main() {
    match 1 {
        1 ..= 3 => {}
        _ => panic!("should match range")
    }
    match 1 {
        1 ..= 3u16 => {}
        _ => panic!("should match range with inferred start type")
    }
    match 1 {
        1u16 ..= 3 => {}
        _ => panic!("should match range with inferred end type")
    }
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_fyskeih6twyb
// Range pattern matching
//
// ferrocene-annotations: fls_6tl1fx99yn6c
// Range patterns
||||||| 1a70eb840fb
=======

//@ reference: patterns.range.type
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
