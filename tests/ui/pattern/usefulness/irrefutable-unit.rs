//@ run-pass

pub fn main() {
    let ((),()) = ((),());
}

// ferrocene-annotations: fls_uh76pw6ykd57
// Refutability

//@ reference: patterns.tuple.refutable
