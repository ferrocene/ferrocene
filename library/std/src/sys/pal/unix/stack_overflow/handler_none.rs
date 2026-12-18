pub unsafe fn init() {}

#[ferrocene::prevalidated]
pub fn make_handler(_main_thread: bool) -> super::Handler {
    super::Handler::null()
}

#[ferrocene::prevalidated]
pub unsafe fn drop_handler(_data: *mut libc::c_void) {}
