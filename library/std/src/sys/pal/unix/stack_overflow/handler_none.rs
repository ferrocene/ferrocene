pub unsafe fn init() {}

#[ferrocene::prevalidated]
pub fn make_handler() -> super::Handler {
    super::Handler::null()
}

pub unsafe fn drop_handler(_data: *mut libc::c_void) {}
