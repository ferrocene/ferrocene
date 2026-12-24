// Test that cfg_attr doesn't emit any attributes when the
// configuration variable is false. This mirrors `cfg-attr-multi-true.rs`

//@ check-pass

#![warn(unused_must_use)]

#[cfg_attr(false, deprecated, must_use)]
struct Struct {}

impl Struct {
    fn new() -> Struct {
        Struct {}
    }
}

fn main() {
    Struct::new();
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_dd9xh3wdjudo
// Attribute cfg_attr
||||||| 8f1368f4836
=======

//@ reference: cfg.cfg_attr.behavior
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
