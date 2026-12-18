#![feature(custom_inner_attributes)]
#![ferrocene::prevalidated]
// formatter interferes with some of these tests
#![rustfmt::skip]

use std::hint::black_box;

pub fn straight(x: u32) -> u32 {
    x
}

pub fn outer(flag: bool) -> bool {
    fn inner(flag: bool) -> bool {
        flag && black_box(true)
    }
    inner(flag)
}

pub fn shared(flag: bool) -> bool {
    if flag { black_box(true) } else { black_box(false) }
}

pub fn adjacent_plain() -> u8 { 8 } pub fn adjacent_cond(b: bool) -> bool { b && black_box(true) }

macro_rules! twice {
    ($value:expr) => { $value && $value };
}

pub fn duplicated(flags: &mut std::array::IntoIter<bool, 2>) -> bool {
    twice!(flags.next().unwrap())
}

pub fn literal(input: bool) -> bool {
    input && false
}

macro_rules! make_thing {
    ($name:ident, $t:ty) => {
        pub fn $name(flag: bool, x: $t) -> $t {
            if flag {
                x.wrapping_add(1)
            } else {
                x.wrapping_sub(1)
            }
        }
    };
}

make_thing!(thing_u8, u8);
make_thing!(thing_u32, u32);

pub fn generic<T: Into<u64>>(flag: bool, x: T) -> u64 {
    if flag { x.into() } else { 0 }
}

pub fn with_closure(values: &[u8]) -> usize {
    values.iter().filter(|&&x| x > 1).count()
}

pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

pub fn never_called(flag: bool) -> bool {
    flag && black_box(true)
}
