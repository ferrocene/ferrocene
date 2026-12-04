//@ aux-build: unvalidated.rs

#![crate_type = "lib"]
#![deny(ferrocene::unvalidated)]

extern crate unvalidated;

#[ferrocene::prevalidated]
pub fn validated() {
    unvalidated::unvalidated();
    //~^ ERROR validated function calls an unvalidated function
    //~| HELP add `#[ferrocene::prevalidated]` to this definition
}
