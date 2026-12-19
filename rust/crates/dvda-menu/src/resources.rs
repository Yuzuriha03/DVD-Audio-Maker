//! Rust ownership for the vendor's private heap and CRT resources.
//! Every export returns normally; only a caller in C may promote a failure to longjmp.
use std::ffi::{c_char, c_int};

pub type ReadRgba =
    unsafe extern "C" fn(*const c_char, *mut u8, usize, *mut u32, *mut u32) -> c_int;
