#[track_caller]
struct S;
//~^^ ERROR attribute cannot be used on

fn main() {}

// ferrocene-annotations: fls_9ucqbbd0s2yo
// Struct Types

//@ reference: attributes.codegen.track_caller.allowed-positions
