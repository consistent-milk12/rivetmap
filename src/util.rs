//! Directly taken from [`hashbrown`].

#![allow(dead_code)]

/// Marks the enclosing branch as cold to steer code generation away from it.
#[cold]
#[inline]
pub const fn cold_path() {}

/// Returns `b`, hinting that the `true` case is the common one.
#[inline]
pub const fn likely(b: bool) -> bool {
    if b {
        true
    } else {
        cold_path();
        false
    }
}

/// Returns `b`, hinting that the `false` case is the common one.
#[inline]
pub const fn unlikely(b: bool) -> bool {
    if b {
        cold_path();
        true
    } else {
        false
    }
}
