// Verify the binding mode shifts - only when no `&` are auto-dereferenced is the
// final default binding mode mutable.

fn main() {
    match &&Some(5i32) {
        Some(n) => {
            *n += 1; //~ ERROR cannot assign to `*n`, which is behind a `&` reference
            let _ = n;
        }
        None => {},
    };

    match &mut &Some(5i32) {
        Some(n) => {
            *n += 1; //~ ERROR cannot assign to `*n`, which is behind a `&` reference
            let _ = n;
        }
        None => {},
    };

    match &&mut Some(5i32) {
        Some(n) => {
            *n += 1; //~ ERROR cannot assign to `*n`, which is behind a `&` reference
            let _ = n;
        }
        None => {},
    };
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_e5td0fa92fay
// Match Expressions
// ferrocene-annotations: fls_142vncdktbin
// Reference Types
||||||| 1a70eb840fb
=======

//@ reference: patterns.ident.binding.nested-references
//@ reference: patterns.ident.binding.ref
//@ reference: patterns.ident.binding.ref-mut
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
