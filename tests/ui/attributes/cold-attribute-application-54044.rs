// https://github.com/rust-lang/rust/issues/54044
#![deny(unused_attributes)] //~ NOTE lint level is defined here

#[cold]
//~^ ERROR attribute cannot be used on
//~| WARN previously accepted
struct Foo;

fn main() {
    #[cold]
    //~^ ERROR attribute cannot be used on
    //~| WARN previously accepted
    5;
}
<<<<<<< ferrocene/release/1.102

// ferrocene-annotations: fls_kpwbpp5hc00s
// Attribute cold
||||||| 8f1368f4836
=======

//@ reference: attributes.codegen.cold.allowed-positions
>>>>>>> rust-lang/rust/beta--generated-by-pull-upstream
