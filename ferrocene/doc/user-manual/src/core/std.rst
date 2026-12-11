.. SPDX-License-Identifier: MIT OR Apache-2.0
   SPDX-FileCopyrightText: The Ferrocene Developers

libstd usage guidelines
=======================

The following restrictions apply to writing a program that links to libstd.

* The program must use the ``#![no_main]`` attribute
* As indicated in the safety manual, the program must be compiled with ``-C panic=abort``

The rest of this page covers the implications of these restrictions and covers other aspects of using the standard library that are relevant to a Functionally Safe application.

``#![no_main]`` attribute
-------------------------

The ``#![no_main]`` attribute indicates that the standard library will *not* include the ``main`` symbol.
Therefore the application must provide said symbol which will be called by the libc startup code.
The ``main`` function must use the ``#[no_mangle]`` attribute to avoid the default symbol mangling that the Rust compiler performs.
Additionally, the signature must match the signature expected by the libc library.
The signature of the ``main`` function is *not* checked by the compiler so defining the function is an unsafe operation.
A minimal ``#![no_main]`` program showcasing a ``main`` function is shown below:

.. code-block:: rust

   #![no_main]

   use core::ffi::{c_char, c_int};

   #[unsafe(no_mangle)]
   fn main(_argc: c_int, argv: *const *const c_char) -> c_int {
       // SAFETY: this argument is always set
       let program_name_cstr = unsafe { argv.read() };
       // SAFETY: pointer is known to point into a null-terminated string
       let retcode = unsafe { puts(program_name_cstr) };
       let exit_code = if retcode > 0 { 0 } else { 101 };
       exit_code
   }

   unsafe extern "C" {
       fn puts(s: *const c_char) -> c_int;
   }


No unwinding
------------

As the program will be compiled with ``-C panic=abort``, all panics will result in an abort.
The implication is that on panics, destructors will *not* run.
In general, destructors must not be relied on for memory safety as they are not guaranteed to run, even when unwinding is available.
Naturally, the libstd API does not rely on destructors running for memory safety.
However, destructors are usually relied on to clean up program external resources like temporary files.
Depending on the usage pattern of the program, it could be useful to perform some cleanup at the start of the program to clean up external resources that the last execution of the program could not clean up.


.. code-block:: rust

   #![no_main]

   #[unsafe(no_mangle)]
   fn main(argc: c_int, argv: *const *const c_char) -> c_int {
       perform_cleanup();
       // .. continue
   }


Additionally, when ``-C panic=abort`` is used, the ``std::panic::catch_unwind`` API will not catch panics as it can only catch unwinding panics.

Global allocator
----------------

libstd comes with a default global allocator that internally calls ``malloc`` and ``free`` from the platforms ``libc``.
This global allocator will abort on an out of memory (OOM) condition.
When using collections, it is recommend to use the ``try_reserve`` API to handle a potential OOM condition via a ``Result`` API.

A lot of the libstd API may internally allocate and there is no exhaustive documentation on which API items may do so.
A common approach to mitigate potential OOM conditions is to only perform all allocations upfront and then reuse those buffers and objects throughout the application.
One way to check that is the case is to have a wrapper over the default global allocator that provides a way to "disable" the allocator;
once the allocator is disabled any new ``alloc``-like operation will make the program fail and report the allocation.
This wrapper can be used during development to identify unwanted memory allocations; backtraces will point into the offending code.
A sketch of such an allocator wrapper is shown below:


.. code-block:: rust

   #![no_main]

   use core::ffi::{c_char, c_int};
   use std::thread;

   #[unsafe(no_mangle)]
   fn main(_argc: c_int, _argv: *const *const c_char) -> c_int {
       // do all allocations upfront
       let xs: Vec<_> = (0..10).collect();

       // prevent further allocations
       heap::disable();

       // this will allocate and panic
       thread::spawn(move || {
           drop(xs);
       });

       0
   }

   mod heap {
       use std::alloc::{self, GlobalAlloc, System};
       use std::sync::atomic::{self, AtomicBool};
       use std::thread;

       #[global_allocator]
       static HEAP: Heap = Heap;

       struct Heap;

       static ENABLED: AtomicBool = AtomicBool::new(true);

       pub fn disable() {
           ENABLED.store(false, atomic::Ordering::Release)
       }

       fn is_enabled() -> bool {
           // re-enable during panicking otherwise backtrace will be absent
           ENABLED.load(atomic::Ordering::Acquire) || thread::panicking()
       }

       unsafe impl GlobalAlloc for Heap {
           unsafe fn alloc(&self, layout: alloc::Layout) -> *mut u8 {
               assert!(is_enabled());
               unsafe { System.alloc(layout) }
           }

           unsafe fn dealloc(&self, ptr: *mut u8, layout: alloc::Layout) {
               unsafe { System.dealloc(ptr, layout) }
           }

           unsafe fn alloc_zeroed(&self, layout: alloc::Layout) -> *mut u8 {
               assert!(is_enabled());
               unsafe { System.alloc_zeroed(layout) }
           }

           unsafe fn realloc(&self, ptr: *mut u8, layout: alloc::Layout, new_size: usize) -> *mut u8 {
               assert!(is_enabled());
               unsafe { System.realloc(ptr, layout, new_size) }
           }
       }
   }


