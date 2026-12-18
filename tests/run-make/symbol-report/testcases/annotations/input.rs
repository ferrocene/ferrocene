#![feature(custom_inner_attributes, stmt_expr_attributes)]
#![rustfmt::skip]
#[ferrocene::prevalidated]
pub fn statements(a: bool, b: bool) -> bool {
    #[ferrocene::annotation("only the first statement")]
    std::hint::black_box(7); a && b
}

#[ferrocene::prevalidated]
pub fn arm(x: Option<u8>) -> u8 {
    match x {
        Some(y) => y,
        #[ferrocene::annotation("only the second arm")]
        None => unreachable!(),
    }
}

#[ferrocene::prevalidated]
pub fn multiline(a: u8) -> u8 {
    #[ferrocene::annotation("the whole `if`")]
    if a == 1 {
        unreachable!();
    }
    a
}

#[ferrocene::annotation("the whole function")]
#[ferrocene::prevalidated]
pub fn function() -> u8 {
    7
}
