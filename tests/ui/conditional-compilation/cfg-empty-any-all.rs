//! Test the behaviour of `cfg(any())` and `cfg(all())`

#[cfg(any())]  // Equivalent to cfg(false)
struct Disabled;

#[cfg(all())]  // Equivalent to cfg(true)
struct Enabled;

fn main() {
    let _ = Disabled; //~ ERROR: cannot find value `Disabled`
    let _ = Enabled;  //  ok
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_fymvsy6ig99a
// Attribute cfg
||||||| 8f1368f4836
=======

//@ reference: cfg.predicate-all
//@ reference: cfg.predicate-any
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
