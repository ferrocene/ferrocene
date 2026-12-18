// Functions that are compiled only once have a linkage name, even if they have lifetime
// parameters. Functions with type or const parameters don't, as each use compiles a new copy.

#[ferrocene::prevalidated]
pub fn plain() {}

#[ferrocene::prevalidated]
pub fn late_bound_lifetime<'a>(x: &'a u8) -> &'a u8 {
    x
}

#[ferrocene::prevalidated]
pub fn early_bound_lifetime<'a: 'a>(x: &'a u8) -> u8 {
    *x
}

pub struct Borrowed<'a>(&'a u8);

impl<'a> Borrowed<'a> {
    #[ferrocene::prevalidated]
    pub fn get(&self) -> u8 {
        *self.0
    }
}

#[ferrocene::prevalidated]
pub fn by_type<T>(x: T) -> T {
    x
}

#[ferrocene::prevalidated]
pub fn by_const<const N: usize>() -> usize {
    N
}

#[ferrocene::prevalidated]
pub fn by_impl_trait(_: impl Copy) {}

pub struct Owned<T>(T);

impl<T: Copy> Owned<T> {
    #[ferrocene::prevalidated]
    pub fn get(&self) -> T {
        self.0
    }
}
