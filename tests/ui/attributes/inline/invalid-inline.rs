#![allow(dead_code)]

#[inline(please,no)] //~ ERROR malformed `inline` attribute
fn a() {
}

#[inline()] //~ ERROR malformed `inline` attribute
fn b() {
}

fn main() {
    a();
    b();
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_ypio6boj3pwf
// Attribute inline
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.inline.syntax
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
