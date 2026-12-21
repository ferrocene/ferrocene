// Test for issue #14581.

fn f((a, a): (isize, isize)) {} //~ ERROR identifier `a` is bound more than once

fn main() {
    let (a, a) = (1, 1);    //~ ERROR identifier `a` is bound more than once
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_urbr5rg9206v
// Tuple Patterns
||||||| 1a70eb840fb
=======

//@ reference: patterns.ident.unique
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
