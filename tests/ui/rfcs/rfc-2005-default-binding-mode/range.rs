//@ run-pass
pub fn main() {
    let i = 5;
    match &&&&i {
        1 ..= 3 => panic!(),
        4 ..= 8 => {},
        _ => panic!(),
    }
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_fyskeih6twyb
// Range Pattern Matching
//
// ferrocene-annotations: fls_6tl1fx99yn6c
// Range Patterns
||||||| 1a70eb840fb
=======

//@ reference: patterns.ident.binding.nested-references
//@ reference: patterns.ident.binding.non-reference
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
