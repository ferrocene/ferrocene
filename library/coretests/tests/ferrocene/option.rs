#[test]
fn option_methods() {
    let s = String::from("hello");
    let mut some = Some(&&s);
    let mut none = None::<&&String>;

    let mut len = None;

    none = none.inspect(|s| {
        len = Some(s.len());
    });
    assert!(len.is_none());
    assert!(none.is_none());

    some = some.inspect(|s| {
        len = Some(s.len());
    });
    assert_eq!(len, Some(5));
    assert!(some.is_some_and(|&x| x == &s));

    assert_eq!(some.copied().cloned().map_or_default(|s| s.len()), 5);
    assert_eq!(none.copied().cloned().map_or_default(|s| s.len()), 0);

    assert_eq!(some.reduce(some, |x, _| x), some);
    assert_eq!(some.reduce(none, |x, _| x), some);
    assert_eq!(none.reduce(some, |x, _| x), some);
    assert_eq!(none.reduce(none, |x, _| x), none);

    assert_eq!(some.xor(some), none);
    assert_eq!(some.xor(none), some);
    assert_eq!(none.xor(some), some);
    assert_eq!(none.xor(none), none);

    assert!(some.filter(|s| s.len() == 5).is_some_and(|&x| x == &s));
    assert!(some.filter(|s| s.len() == 4).is_none());
    assert!(none.filter(|_| true).is_none());

    let mut x = 5i32;

    assert!(Some(&mut x).cloned().is_some_and(|x| x == 5));
    assert!(Some(&mut x).copied().is_some_and(|x| x == 5));

    assert!(None::<&mut i32>.cloned().is_none());
    assert!(None::<&mut i32>.copied().is_none());

    assert_eq!(Some(Some(0i32)).flatten(), Some(0));
    assert_eq!(Some(None::<i32>).flatten(), None);
    assert_eq!(None::<Option<i32>>.flatten(), None);
}

#[test]
#[should_panic = "reached"]
fn filter_option() {
    let _ = Some("foo").filter(|_| panic!("reached"));
}

#[test]
#[should_panic = "reached"]
fn inspect_option() {
    let _ = Some("foo").inspect(|_| panic!("reached"));
}

// Covers <core::option::Item<A> as core::iter::traits::exact_size::ExactSizeIterator>::len
#[test]
fn test_item_exact_size_iterator_some() {
    core::option::ferrocene_test::test_item_exact_size_iterator_some();
}

// Covers <core::option::Item<A> as core::iter::traits::exact_size::ExactSizeIterator>::len
#[test]
fn test_item_exact_size_iterator_none() {
    core::option::ferrocene_test::test_item_exact_size_iterator_none();
}

#[test]
fn test_ok_or_else() {
    assert_eq!(Some(1).ok_or_else(|| panic!()), Ok(1));
    assert_eq!(None::<i32>.ok_or_else(|| 1), Err(1));
}

#[test]
fn test_filter() {
    assert_eq!(Some(1).filter(|&x| x > 1), None);
    assert_eq!(Some(1).filter(|&x| x <= 1), Some(1));
    assert_eq!(None::<i32>.filter(|_| panic!()), None);
}

#[test]
fn test_unwrap_or_default() {
    assert_eq!(Some(666u32).unwrap_or_default(), 666);
    assert_eq!(None::<u32>.unwrap_or_default(), 0);
}

#[test]
fn test_clone_from() {
    let mut placeholder: Option<i32> = Some(0);

    placeholder.clone_from(&Some(1));
    assert_eq!(placeholder, Some(1));

    placeholder.clone_from(&None);
    assert_eq!(placeholder, None);
}

#[test]
fn test_from() {
    let mut opt = Option::from(1);
    assert_eq!(opt, Some(1));

    let opt_ref = Option::<&i32>::from(&opt);
    assert_eq!(opt_ref, Some(&1));

    let opt_ref_mut = Option::<&mut i32>::from(&mut opt);
    assert_eq!(opt_ref_mut, Some(&mut 1));
}
