//! Raw table storage: the single allocation, bucket metadata, and slot plane.
//!
//! The main reference is definitely going to be [`hashbrown`]. For now, I am
//! working out the initial ideas I am thinking about, mainly two
//! candiate homes per key, load adaptive placement ladder and cuckoo style
//! relocation.

#![allow(dead_code)]

use crate::sealed::Sealed;

/// Per-bucket spill summary for keys whose primary home is this bucket.
///
/// Counts the live keys whose primary home is this bucket but that currently
/// reside in their alternate home. The encoding is:
///
/// - `0`: exact zero. No such displaced key exists, so a lookup or existence
///   check may stop at the primary home.
/// - `1 ..= SATURATED - 1`: an exact displaced-key count.
/// - `SATURATED`: dirty. The true count is unknown until a rebuild restores it.
///
/// The rule that keeps the summary free of false negatives: a dirty summary is
/// never stepped back toward zero. Only a rebuild restores an exact value. A
/// nonzero summary may be a false positive after saturation, never a false
/// negative, so a live displaced key is always found.
///
/// Refs: the per-bucket summary is sort of from Cuckoo++'s [1] moved counter
/// and Horton tables displaced-key pruning [2],
/// and is the same family of idea as `IcebergHT`'s overflow indicator [3].
/// The modification here is to use one exact-until-saturation
/// counter directly as the alternate-home prune, where Cuckoo++ used its counter
/// only to reset a Bloom filter. The dirty state that never steps back toward zero
/// is an addition.
///
/// [1] <https://arxiv.org/abs/1712.09624>
/// [2] <https://www.usenix.org/conference/atc16/technical-sessions/presentation/breslow>
/// [3] <https://arxiv.org/abs/2210.04068>
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Spill(u16);

impl Spill {
    /// Dirty sentinel. The displaced-key count is unknown until a rebuild.
    pub const SATURATED: u16 = u16::MAX;

    /// The exact-zero summary.
    pub const ZERO: Self = Self(0);

    /// Returns `true` when the summary is exactly zero.
    ///
    /// A zero summary proves no key displaced from this lives in its
    /// alternate home, so callers may skip the alternate-home probe.
    #[inline]
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` when a probe of the alternate home is required.
    ///
    /// True for every nonzero summary, exact or dirty.
    #[inline]
    #[must_use]
    pub const fn requires_alternate_probe(self) -> bool {
        self.0 != 0
    }

    /// Returns `true` when the summary is saturated (dirty).
    #[inline]
    #[must_use]
    pub const fn is_dirty(self) -> bool {
        self.0 == Self::SATURATED
    }

    /// Returns the exact displaced-key count, or `None` when dirty.
    #[inline]
    #[must_use]
    pub const fn exact_count(self) -> Option<u16> {
        if self.is_dirty() { None } else { Some(self.0) }
    }

    /// Records a displacement from this bucket into an alternate home.
    ///
    /// Steps an exact count up by one, becoming dirty if it reaches the
    /// saturation sentinel. A dirty summary stays dirty.
    #[inline]
    pub const fn record_displacement(&mut self) {
        if self.0 != Self::SATURATED {
            self.0 += 1;
        }
    }

    /// Records a return from an alternate home back into this bucket.
    ///
    /// Steps an exact count down by one. A dirty summary stays dirty, which keeps
    /// the summary free of false negatives across repeated returns.
    #[inline]
    pub const fn record_return(&mut self) {
        debug_assert!(self.0 != 0, "spill return on an exact-zero summary");

        if (self.0 != 0) && (self.0 != Self::SATURATED) {
            self.0 -= 1;
        }
    }

    /// Builds a summary from a freshly counted displaced-key total.
    ///
    /// Used by a rebuild to restore exactness when the count is representable.
    /// A total at or beyong the saturation sentinel becomes dirty, which remains
    /// false-positive-only.
    #[inline]
    #[must_use]
    pub fn recomputed(count: usize) -> Self {
        match u16::try_from(count) {
            Ok(c) if c < Self::SATURATED => Self(c),

            _ => Self(Self::SATURATED),
        }
    }
}

/// Compile-time selection of a bucket width and its metadata record.
///
/// A bucket holds `WIDTH` slots and one `Meta` record.
pub trait BucketWidth: Sealed {
    const WIDTH: usize;

    const META_SIZE: usize;

    const META_ALIGN: usize;

    type Meta;
}
