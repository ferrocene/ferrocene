use std::hint::black_box;

fn main() {
    black_box(fixture::straight(3));
    black_box(fixture::outer(true));
    black_box(fixture::shared(true));
    black_box(fixture::adjacent_plain());
    black_box(fixture::adjacent_cond(true));
    black_box(fixture::duplicated(&mut [true, false].into_iter()));
    black_box(fixture::literal(true));
    black_box(fixture::literal(false));
    black_box(fixture::thing_u8(true, 5));
    black_box(fixture::thing_u32(false, 5));
    black_box(fixture::generic(true, 5u8));
    black_box(fixture::generic(false, 5u32));
    black_box(fixture::with_closure(&[1, 2]));
    black_box(fixture::longest("a", "bc"));
    black_box(fixture::between(1));
    black_box(fixture::chained(1, 2, 3));
    black_box(fixture::chained_overlap(1, 2, 3));
    black_box(fixture::chained_late(1, 2, 3));
    black_box(fixture::after(1));
    black_box(fixture::scoped(1, true));
    black_box(fixture::scoped(0, true));
}
