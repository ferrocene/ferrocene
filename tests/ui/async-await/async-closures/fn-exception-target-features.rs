//@ edition: 2021
//@ only-x86_64

use std::future::Future;
use std::pin::Pin;

#[target_feature(enable = "sse2")]
fn target_feature() -> Pin<Box<dyn Future<Output = ()> + 'static>> {
    todo!()
}

fn test(f: impl AsyncFn()) {}

fn main() {
    test(target_feature); //~ ERROR the trait bound
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_spdmit5fy7el
// Attribute target_feature
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.target_feature.fn-traits
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
