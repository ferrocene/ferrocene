#[test]
fn try_cast_aligned() {
    let x = 0u64;

    let aligned: *const u64 = &x;
    let unaligned = unsafe { aligned.byte_add(1) };

    assert!(aligned.try_cast_aligned::<u32>().is_some());
    assert!(unaligned.try_cast_aligned::<u32>().is_none());
}

// covers `core::ptr::const_ptr::<impl *const T>::align_offset`
#[test]
#[should_panic = "align_offset: align is not a power-of-two"]
fn non_power_of_two_align_offset() {
    let ptr: *const () = &();
    let _ = ptr.align_offset(3);
}

// covers:
// - `core::ptr::non_null::NonNull::<T>::sub`
// - `core::ptr::mut_ptr::<impl *mut T>::sub`
#[test]
fn zst_sub_is_noop() {
    let ptr = core::ptr::NonNull::from_ref(&());
    // SAFETY: `ptr` is a pointer to a ZST so subtracting anything from it is a noop.
    assert_eq!(ptr, unsafe { ptr.sub(isize::MAX as usize) });
    assert_eq!(ptr.as_ptr(), unsafe { ptr.as_ptr().sub(isize::MAX as usize) });
}

// covers:
// - `core::ptr::const_ptr::<impl core::cmp::Ord for *const T>::cmp`
// - `core::ptr::const_ptr::<impl core::cmp::PartialOrd for *const T>::ge`
// - `core::ptr::const_ptr::<impl core::cmp::PartialOrd for *const T>::gt`
// - `core::ptr::const_ptr::<impl core::cmp::PartialOrd for *const T>::le`
// - `core::ptr::const_ptr::<impl core::cmp::PartialOrd for *const T>::lt`
// - `core::ptr::const_ptr::<impl core::cmp::PartialOrd for *const T>::partial_cmp`
#[test]
fn ptr_partial_ord() {
    let arr = [0, 1];

    let fst = arr.as_ptr();
    let snd = unsafe { fst.add(1) };

    assert!(fst.le(&fst));
    assert!(fst.le(&snd));
    assert!(fst.lt(&snd));

    assert!(snd.ge(&snd));
    assert!(snd.ge(&fst));
    assert!(snd.gt(&fst));

    assert_eq!(fst.partial_cmp(&fst), Some(core::cmp::Ordering::Equal));
    assert_eq!(fst.partial_cmp(&snd), Some(core::cmp::Ordering::Less));
    assert_eq!(snd.partial_cmp(&fst), Some(core::cmp::Ordering::Greater));
}

// covers:
// - `core::ptr::read_volatile`
// - `core::ptr::write_volatile`
#[test]
fn volatile_ops() {
    let mut x = 0;
    let y = &mut x as *mut i32;

    unsafe {
        std::ptr::write_volatile(y, 12);
        assert_eq!(std::ptr::read_volatile(y), 12);
    }
}

// Cover `<core::ptr::non_null::NonNull<T> as core::fmt::Debug>::fmt`.
#[test]
fn test_non_null_debug_fmt() {
    let x = 5;
    let ptr = core::ptr::NonNull::from_ref(&x);
    assert_eq!(format!("{ptr:?}"), format!("{:?}", ptr.as_ptr()));
}

// Cover `<core::ptr::non_null::NonNull<T> as core::fmt::Pointer>::fmt`.
#[test]
fn test_non_null_pointer_fmt() {
    let x = 5;
    let ptr = core::ptr::NonNull::from_ref(&x);
    assert_eq!(format!("{ptr:p}"), format!("{:p}", ptr.as_ptr()));
}

// Cover `<core::ptr::metadata::DynMetadata<Dyn> as core::clone::Clone>::clone`.
#[test]
fn test_dyn_metadata_clone() {
    let x = 5;
    let r = &x as &dyn core::fmt::Debug;

    let metadata = core::ptr::metadata(r);
    assert_eq!(metadata, metadata.clone());
}

// Cover `core::ptr::replace`.
#[test]
fn test_zst_replace() {
    let src = ();
    let mut dst = ();
    unsafe { core::ptr::replace(&mut dst, src) };
}

#[test]
fn test_guaranteed_eq() {
    let arr = [0, 1, 2];
    let ptr = arr.as_ptr();
    assert_eq!(ptr.guaranteed_eq(ptr), Some(true));
    assert_eq!(ptr, ptr);

    let ptr2 = arr.get(0).unwrap();
    assert_eq!(ptr, ptr2);

    let ptr3 = arr.get(1).unwrap();
    assert_eq!(ptr.guaranteed_eq(ptr3), Some(false));
    assert_ne!(ptr, ptr3);
}

#[test]
fn test_clone() {
    let mut arr = [0, 1, 2];

    let ptr = arr.as_ptr();
    let mut_ptr = arr.as_mut_ptr();
    let non_null = core::ptr::NonNull::new(mut_ptr).unwrap();

    assert_eq!(Clone::clone(&ptr), ptr);
    assert_eq!(Clone::clone(&mut_ptr), mut_ptr);
    assert_eq!(Clone::clone(&non_null), non_null);
}

#[test]
fn test_as_array() {
    let mut arr = u32::MAX.to_ne_bytes();

    let ptr = &arr as *const [u8];
    assert!(ptr.as_array::<{ core::mem::size_of::<u32>() }>().is_some());
    assert!(ptr.as_array::<{ core::mem::size_of::<u64>() }>().is_none());

    let mut_ptr = &mut arr as *mut [u8];
    assert!(mut_ptr.as_mut_array::<{ core::mem::size_of::<u32>() }>().is_some());
    assert!(mut_ptr.as_mut_array::<{ core::mem::size_of::<u64>() }>().is_none());
}

#[test]
fn test_is_empty() {
    let arr: [u8; 0] = [];

    let ptr = &arr as *const [u8];
    assert!(ptr.is_empty());
}
