#[test]
#[should_panic]
fn test_invalid_clamp() {
    assert!(true.clamp(true, false));
}
