// Check that or patterns are lowered correctly in `if let` and `while let` expressions.
//@ run-pass

fn main() {
    let mut opt = Some(3);
    let mut w = Vec::new();
    while let Some(ref mut val @ (3 | 4 | 6)) = opt {
        w.push(*val);
        *val += 1;
    }
    assert_eq!(w, [3, 4]);
    if let &(None | Some(6 | 7)) = &opt {
        unreachable!();
    }
    if let Some(x @ (4 | 5 | 6)) = opt {
        assert_eq!(x, 5);
    } else {
        unreachable!();
    }
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_p0t1ch115tra
// If Let Expressions
//
// ferrocene-annotations: fls_m6kd5i9dy8dx
// While Let Loops
||||||| 1a70eb840fb
=======

//@ reference: patterns.behavior.nested-or-patterns
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
