//! Until that work lands, the public [`RivetMap`] type here is a temporary facade
//! backed by [`HashMap`]. It is buildable and API-shaped but does not implement the
//! high-load architecture yet.

#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![warn(missing_docs)]

mod group;
mod hash;
mod map;
mod probe;
mod raw;
mod resize;
mod sealed;
mod util;

use std::borrow::Borrow;
use std::collections::HashMap;
use std::collections::hash_map::{Entry, IntoIter, Iter, IterMut, RandomState};
use std::hash::{BuildHasher, Hash};

/// Just [`HashMap`]
#[derive(Clone, Debug)]
pub struct RivetMap<K, V, S = RandomState> {
    inner: HashMap<K, V, S>,
}

impl<K, V> RivetMap<K, V, RandomState> {
    /// Creates an empty map with a randomized default hasher.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }

    /// Creates an empty map with space for at least `capacity` entries.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: HashMap::with_capacity(capacity),
        }
    }
}

impl<K, V, S> RivetMap<K, V, S>
where
    S: BuildHasher,
{
    /// Creates an empty map with the supplied hash builder.
    #[must_use]
    pub const fn with_hasher(hash_builder: S) -> Self {
        Self {
            inner: HashMap::with_hasher(hash_builder),
        }
    }

    /// Creates an empty map with capacity and the supplied hash builder.
    #[must_use]
    pub fn with_capacity_and_hasher(capacity: usize, hash_builder: S) -> Self {
        Self {
            inner: HashMap::with_capacity_and_hasher(capacity, hash_builder),
        }
    }

    /// Returns the number of stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` when the map has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Returns the number of entries the current allocation can hold before
    /// growing under the scaffold implementation.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }

    /// Returns the current physical slot capacity.
    ///
    /// In the scaffold this is identical to [`capacity`](Self::capacity). The
    /// real implementation will report the number of bucketed data slots.
    #[must_use]
    pub fn slot_capacity(&self) -> usize {
        self.capacity()
    }

    /// Returns `len / slot_capacity`.
    ///
    /// Empty maps report `0.0`.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "load-factor reporting is an approximate diagnostic value"
    )]
    pub fn load_factor(&self) -> f64 {
        let slots = self.slot_capacity();
        if slots == 0 {
            0.0
        } else {
            self.len() as f64 / slots as f64
        }
    }

    /// Returns an iterator over key/value pairs.
    pub fn iter(&self) -> Iter<'_, K, V> {
        self.inner.iter()
    }

    /// Returns a mutable iterator over key/value pairs.
    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        self.inner.iter_mut()
    }

    /// Removes all entries.
    pub fn clear(&mut self) {
        self.inner.clear();
    }
}

impl<K, V, S> RivetMap<K, V, S>
where
    K: Eq + Hash,
    S: BuildHasher,
{
    /// Inserts `key` and `value`, returning the old value when the key existed.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.inner.insert(key, value)
    }

    /// Returns a shared reference to the value for `key`.
    #[must_use]
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.inner.get(key)
    }

    /// Returns a mutable reference to the value for `key`.
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.inner.get_mut(key)
    }

    /// Returns `true` when `key` is present.
    #[must_use]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.inner.contains_key(key)
    }

    /// Removes `key`, returning the stored value when present.
    pub fn remove<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.inner.remove(key)
    }

    /// Returns the entry API for `key`.
    pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
        self.inner.entry(key)
    }
}

impl<K, V, S> Default for RivetMap<K, V, S>
where
    S: Default,
{
    fn default() -> Self {
        Self {
            inner: HashMap::with_hasher(S::default()),
        }
    }
}

impl<K, V, S> Extend<(K, V)> for RivetMap<K, V, S>
where
    K: Eq + Hash,
    S: BuildHasher + Default,
{
    fn extend<T>(&mut self, iter: T)
    where
        T: IntoIterator<Item = (K, V)>,
    {
        self.inner.extend(iter);
    }
}

impl<K, V, S> FromIterator<(K, V)> for RivetMap<K, V, S>
where
    K: Eq + Hash,
    S: BuildHasher + Default,
{
    fn from_iter<T>(iter: T) -> Self
    where
        T: IntoIterator<Item = (K, V)>,
    {
        let mut map = Self::default();
        map.extend(iter);
        map
    }
}

impl<K, V, S> IntoIterator for RivetMap<K, V, S> {
    type IntoIter = IntoIter<K, V>;
    type Item = (K, V);

    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}

impl<'a, K, V, S> IntoIterator for &'a RivetMap<K, V, S>
where
    S: BuildHasher,
{
    type IntoIter = Iter<'a, K, V>;
    type Item = (&'a K, &'a V);

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, K, V, S> IntoIterator for &'a mut RivetMap<K, V, S>
where
    S: BuildHasher,
{
    type IntoIter = IterMut<'a, K, V>;
    type Item = (&'a K, &'a mut V);

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}
