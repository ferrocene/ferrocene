use core::ops::{Bound, ControlFlow, RangeBounds};

#[test]
fn control_flow_is_methods() {
    let c = ControlFlow::<i32, i32>::Continue(0);
    assert!(c.is_continue());
    assert!(!c.is_break());

    let b = ControlFlow::<i32, i32>::Break(1);
    assert!(!b.is_continue());
    assert!(b.is_break());
}

#[test]
fn control_flow_into_value() {
    let c = ControlFlow::<i32, i32>::Continue(0);
    assert_eq!(c.into_value(), 0);

    let b = ControlFlow::<i32, i32>::Break(1);
    assert_eq!(b.into_value(), 1);
}

#[test]
fn control_flow_continue_value() {
    let c = ControlFlow::<i32, i32>::Continue(0);
    assert_eq!(c.continue_value(), Some(0));

    let b = ControlFlow::<i32, i32>::Break(1);
    assert_eq!(b.continue_value(), None);
}

#[test]
fn bound_methods() {
    let one = Bound::Included(&0).copied().map(|x| x + 1);
    assert_eq!(one, Bound::Included(1));

    let two = Bound::Excluded(&1).copied().map(|x| x + 1);
    assert_eq!(two, Bound::Excluded(2));

    let unbounded = Bound::<&i32>::Unbounded.copied().map(|x| x + 1);
    assert_eq!(unbounded, Bound::Unbounded);
}

#[test]
fn range_bound_map() {
    use Bound::*;

    let bound_string = Included("Hello, World!");
    assert_eq!(bound_string.map(|s| s.len()), Included(13));

    let bound_string = Excluded("Hello, World!");
    assert_eq!(bound_string.map(|s| s.len()), Excluded(13));

    let unbounded_string: Bound<String> = Unbounded;
    assert_eq!(unbounded_string.map(|s| s.len()), Unbounded);
}

#[test]
fn wrapped_call_once() {
    core::ferrocene_test::test_wrapped_call_once();
}

// Covers: <core::ops::range::RangeInclusive<A> as core::iter::range::RangeInclusiveIteratorImpl>::{spec_next,spec_next_back,spec_try_fold,spec_try_rfold}
#[test]
fn test_range_inclusive_iterator_impl() {
    #[derive(Clone, Debug, PartialEq, PartialOrd)]
    struct UntrustedStep(i32);

    impl core::iter::Step for UntrustedStep {
        fn steps_between(start: &Self, end: &Self) -> (usize, Option<usize>) {
            i32::steps_between(&start.0, &end.0)
        }

        fn forward_checked(start: Self, count: usize) -> Option<Self> {
            i32::forward_checked(start.0, count).map(|a| UntrustedStep(a))
        }

        fn backward_checked(start: Self, count: usize) -> Option<Self> {
            i32::backward_checked(start.0, count).map(|a| UntrustedStep(a))
        }

        fn forward_overflowing(start: Self, count: usize) -> (Self, bool) {
            let (s, overflowing) = i32::forward_overflowing(start.0, count);
            (Self(s), overflowing)
        }

        fn backward_overflowing(start: Self, count: usize) -> (Self, bool) {
            let (s, overflowing) = i32::backward_overflowing(start.0, count);
            (Self(s), overflowing)
        }
    }

    let mut ri = core::ops::RangeInclusive::new(UntrustedStep(0), UntrustedStep(5));

    assert_eq!(Some(UntrustedStep(0)), ri.next());
    assert_eq!(Some(UntrustedStep(5)), ri.next_back());

    let mut ri2 = ri.clone();
    assert_eq!(Some(10), ri2.try_fold(0, |acc, x| Some(acc + x.0)));

    let mut ri3 = ri.clone();
    assert_eq!(Some(10), ri3.try_rfold(0, |acc, x| Some(acc + x.0)));
}

// Covers `core::iter::range::<impl core::iter::traits::iterator::Iterator for core::ops::range::RangeInclusive<A>>::count`
#[test]
fn range_inclusve_count_empty() {
    assert_eq!((3..=2).count(), 0);
}

// Covers `core::slice::index::try_into_slice_range`
#[test]
fn test_try_into_slice_range_end_excluded_gt_len() {
    use core::slice::SliceIndex;
    assert_eq!((Bound::Unbounded, Bound::Excluded(10)).get([0, 1].as_slice()), None);
}

// Covers `<core::ops::range::Range<T> as core::iter::range::RangeIteratorImpl>::spec_nth`
#[test]
fn test_range_spec_nth() {
    assert_eq!((0..5_u16).nth(u32::MAX as usize), None);
}

// Covers `<core::ops::range::Range<T> as core::iter::range::RangeIteratorImpl>::spec_nth_back`
#[test]
fn test_range_spec_nth_back() {
    assert_eq!((0..5_u16).nth_back(u32::MAX as usize), None);
}

#[test]
fn test_range_into_bounds() {
    use core::ops::IntoBounds;

    assert_eq!((0..5).into_bounds(), (Bound::Included(0), Bound::Excluded(5)));
    assert_eq!((0..=5).into_bounds(), (Bound::Included(0), Bound::Included(5)));
    assert_eq!((0..).into_bounds(), (Bound::Included(0), Bound::Unbounded));
    assert_eq!((..5).into_bounds(), (Bound::Unbounded, Bound::Excluded(5)));
    assert_eq!((..=5).into_bounds(), (Bound::Unbounded, Bound::Included(5)));
    assert_eq!((..).into_bounds(), (Bound::<i32>::Unbounded, Bound::<i32>::Unbounded));

    let mut range = 0..=0;
    assert_eq!(range.clone().into_bounds(), (Bound::Included(0), Bound::Included(0)));
    range.next().unwrap();
    assert_eq!(range.into_bounds(), (Bound::Included(1), Bound::Included(0)));

    let r = (Bound::Included(0), Bound::Excluded(5));
    assert_eq!(r.into_bounds(), r);
}

#[test]
fn test_range_start_bound() {
    assert_eq!((0..5).start_bound(), Bound::Included(&0));
    assert_eq!((0..=5).start_bound(), Bound::Included(&0));
    assert_eq!((0..).start_bound(), Bound::Included(&0));
    assert_eq!((..5).start_bound(), Bound::<&i32>::Unbounded);
    assert_eq!((..=5).start_bound(), Bound::<&i32>::Unbounded);
    assert_eq!((..).start_bound(), Bound::<&i32>::Unbounded);

    assert_eq!((&0..&5).start_bound(), Bound::Included(&0));
    assert_eq!((&0..=&5).start_bound(), Bound::Included(&0));
    assert_eq!((&0..).start_bound(), Bound::Included(&0));
    assert_eq!((..&5).start_bound(), Bound::<&i32>::Unbounded);
    assert_eq!((..=&5).start_bound(), Bound::<&i32>::Unbounded);
    assert_eq!((..).start_bound(), Bound::<&i32>::Unbounded);
}

#[test]
fn test_range_end_bound() {
    assert_eq!((0..5).end_bound(), (Bound::Excluded(&5)));
    assert_eq!((0..=5).end_bound(), (Bound::Included(&5)));
    assert_eq!((0..).end_bound(), (Bound::<&i32>::Unbounded));
    assert_eq!((..5).end_bound(), (Bound::Excluded(&5)));
    assert_eq!((..=5).end_bound(), (Bound::Included(&5)));
    assert_eq!((..).end_bound(), (Bound::<&i32>::Unbounded));

    assert_eq!((&0..&5).end_bound(), (Bound::Excluded(&5)));
    assert_eq!((&0..=&5).end_bound(), (Bound::Included(&5)));
    assert_eq!((&0..).end_bound(), (Bound::<&i32>::Unbounded));
    assert_eq!((..&5).end_bound(), (Bound::Excluded(&5)));
    assert_eq!((..=&5).end_bound(), (Bound::Included(&5)));
    assert_eq!((..).end_bound(), (Bound::<&i32>::Unbounded));
}

#[test]
fn test_bound_as_ref() {
    assert_eq!(Bound::Included(3).as_ref(), Bound::Included(&3));
    assert_eq!(Bound::Excluded(3).as_ref(), Bound::Excluded(&3));
    assert_eq!(Bound::<i32>::Unbounded.as_ref(), Bound::<&i32>::Unbounded);
}

#[test]
fn test_bound_as_mut() {
    assert_eq!(Bound::Included(3).as_mut(), Bound::Included(&mut 3));
    assert_eq!(Bound::Excluded(3).as_mut(), Bound::Excluded(&mut 3));
    assert_eq!(Bound::<i32>::Unbounded.as_mut(), Bound::<&mut i32>::Unbounded);
}

#[test]
fn test_closure_impl_for_refs() {
    fn calls_closure<T, F: Fn(T) -> T>(f: F, t: T) -> T {
        f(t)
    }

    calls_closure(&(|x: i32| x), 0);
    calls_closure(&core::convert::identity::<i32>, 0);
}

#[test]
fn map_continue() {
    assert_eq!(
        ControlFlow::<char, i32>::Continue(3).map_continue(|n| n.is_positive()),
        ControlFlow::<char, bool>::Continue(true)
    );
    assert_eq!(
        ControlFlow::<char, i32>::Break('b').map_continue(|n| n.is_positive()),
        ControlFlow::<char, bool>::Break('b')
    );
}
