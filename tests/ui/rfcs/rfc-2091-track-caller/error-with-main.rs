#[track_caller] //~ ERROR `main` function is not allowed to be
fn main() {
    panic!("{}: oh no", std::panic::Location::caller());
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_qcb1n9c0e5hz
// Functions
//
// ferrocene-annotations: fls_8jb3sjqamdpu
// Program Entry Point
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.track_caller.allowed-positions
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
