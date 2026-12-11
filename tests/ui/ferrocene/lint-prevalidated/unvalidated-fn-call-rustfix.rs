//@ run-rustfix

#![crate_type = "lib"]
#![deny(ferrocene::unvalidated)]

#[ferrocene::prevalidated]
pub fn validated() {
    unvalidated(); //~ ERROR validated function calls an unvalidated function
}

fn unvalidated() {}
