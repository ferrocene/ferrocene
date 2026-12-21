//@ run-pass

// Regression test for #47096.

fn foo(s: &[i32]) -> &[i32] {
    let &[ref xs @ ..] = s;
    xs
}

fn main() {
    let x = [1, 2, 3];
    let y = foo(&x);
    assert_eq!(x, y);
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_57ic33pwdvp3
// Slice pattern matching
//
// ferrocene-annotations: fls_qte70mgzpras
// Slice patterns
||||||| 1a70eb840fb
=======

//@ reference: patterns.slice.refutable-slice
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
