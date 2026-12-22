//@ only-x86_64

#[target_feature(enable = "avx2")]
fn main() {}
//~^ ERROR `main` function is not allowed to have `#[target_feature]`
<<<<<<< ferrocene/main

// ferrocene-annotations: fls_8jb3sjqamdpu
// Program Entry Point
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.target_feature.allowed-positions
>>>>>>> rust-lang/rust/HEAD--generated-by-pull-upstream
