pub fn main() {
    let sl: &[u8] = b"foo";

    match sl { //~ ERROR non-exhaustive patterns
        [first, remainder @ ..] => {},
    };
}
<<<<<<< ferrocene/main

// ferrocene-annotations: fls_qte70mgzpras
// Slice Patterns
// ferrocene-annotations: fls_e5td0fa92fay
// Match Expressions
||||||| 1a70eb840fb
=======

//@ reference: patterns.slice.refutable-slice
>>>>>>> rust-lang/rust/HEAD--generated-by-pull-upstream
