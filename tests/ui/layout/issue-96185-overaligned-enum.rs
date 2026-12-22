//@ normalize-stderr: "randomization_seed: \d+" -> "randomization_seed: $$SEED"
#![crate_type = "lib"]
#![feature(rustc_attrs)]

// This cannot use `Scalar` abi since there is padding.
#[rustc_dump_layout(debug)]
#[repr(align(8))]
pub enum Aligned1 { //~ ERROR: layout_of
    Zero = 0,
    One = 1,
}

// This should use `Scalar` abi.
#[rustc_dump_layout(debug)]
#[repr(align(1))]
pub enum Aligned2 { //~ ERROR: layout_of
    Zero = 0,
    One = 1,
}
<<<<<<< ferrocene/main

// ferrocene-annotations: fls_aibb2quva4mn
// Attribute repr
||||||| 8f1368f4836
=======

//@ reference: layout.repr.alignment.enum
>>>>>>> rust-lang/rust/HEAD--generated-by-pull-upstream
