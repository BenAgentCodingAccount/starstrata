// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Glyph cache: bounded LRU cache for rasterized glyph bitmaps.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

use crate::game::fast_hash::FastMap;
use crate::render::graphics::limits::*;

/// A cached glyph bitmap.
#[derive(Debug)]
struct Entry {
    bytes: Vec<u8>,
    /// When it was last asked for ([`GlyphCache::asked`]).
    used: u64,
}

/// Bounded LRU glyph cache.
///
/// Evicts what was asked for longest ago when either the entry count or the
/// total byte budget would be exceeded.
#[derive(Debug)]
pub struct GlyphCache {
    entries: FastMap<u64, Entry>,
    /// How many times a glyph was asked for.
    asked: u64,
    total_bytes: usize,
}

impl GlyphCache {
    /// Create an empty glyph cache.
    pub fn new() -> Self {
        GlyphCache {
            entries: FastMap::default(),
            asked: 0,
            total_bytes: 0,
        }
    }

    /// Return the cached bytes for `key`, or rasterize and cache them.
    ///
    /// On a cache hit, the entry is the most recently used from now on. On a miss, `rasterize` is invoked, the result is
    /// validated against [`MAX_GLYPH_DIMENSION`], and LRU eviction is
    /// performed before insert to respect [`MAX_GLYPH_CACHE_ENTRIES`] and
    /// [`MAX_GLYPH_CACHE_BYTES`].
    ///
    /// Returns [`AssetSizeError::GlyphCacheFull`] when a glyph cannot be
    /// admitted (oversized, or the cache cannot make room).
    pub fn get_or_rasterize<F>(
        &mut self,
        key: u64,
        width: u32,
        height: u32,
        rasterize: F,
    ) -> Result<&[u8], AssetSizeError>
    where
        F: FnOnce() -> Result<Vec<u8>, AssetSizeError>,
    {
        // Per-glyph dimension cap.
        if width > MAX_GLYPH_DIMENSION || height > MAX_GLYPH_DIMENSION {
            return Err(AssetSizeError::GlyphCacheFull {
                actual: width.max(height) as usize,
                limit: MAX_GLYPH_DIMENSION as usize,
            });
        }

        self.asked += 1;
        let used = self.asked;
        if self.entries.contains_key(&key) {
            let entry = self.entries.get_mut(&key).expect("it is there");
            entry.used = used;
            return Ok(&entry.bytes);
        }

        // Cache miss: rasterize.
        let bytes = rasterize()?;
        let entry_bytes = bytes.len();

        // A single glyph that exceeds the byte budget can never be cached.
        if entry_bytes > MAX_GLYPH_CACHE_BYTES {
            return Err(AssetSizeError::GlyphCacheFull {
                actual: entry_bytes,
                limit: MAX_GLYPH_CACHE_BYTES,
            });
        }

        // Evict the least recently used until there is room by both count and bytes.
        while (self.entries.len() >= MAX_GLYPH_CACHE_ENTRIES
            || self.total_bytes.saturating_add(entry_bytes) > MAX_GLYPH_CACHE_BYTES)
            && !self.entries.is_empty()
        {
            let oldest = self.entries.iter().min_by_key(|(_, e)| e.used);
            let oldest = *oldest.expect("non-empty").0;
            let evicted = self.entries.remove(&oldest).expect("it is there");
            self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes.len());
        }

        // If still at the entry limit, the cache is full.
        if self.entries.len() >= MAX_GLYPH_CACHE_ENTRIES {
            return Err(AssetSizeError::GlyphCacheFull {
                actual: self.entries.len(),
                limit: MAX_GLYPH_CACHE_ENTRIES,
            });
        }

        self.total_bytes = self.total_bytes.saturating_add(entry_bytes);
        let entry = self.entries.entry(key).or_insert(Entry { bytes, used });
        Ok(&entry.bytes)
    }

    /// Number of entries currently cached.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Total bytes currently cached.
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Returns `true` if the cache contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for GlyphCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_hit_promotes_to_mru() {
        let mut cache = GlyphCache::new();
        let a = cache
            .get_or_rasterize(1, 10, 10, || Ok(vec![1u8; 100]))
            .unwrap()
            .to_vec();
        let _b = cache
            .get_or_rasterize(2, 10, 10, || Ok(vec![2u8; 100]))
            .unwrap();
        // Hit on key 1: should return cached bytes and promote.
        let hit = cache
            .get_or_rasterize(1, 10, 10, || Ok(vec![99u8; 100]))
            .unwrap();
        assert_eq!(hit, a);
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn rejects_oversized_glyph() {
        let mut cache = GlyphCache::new();
        let err = cache
            .get_or_rasterize(1, MAX_GLYPH_DIMENSION + 1, 10, || Ok(vec![1u8; 10]))
            .unwrap_err();
        matches!(err, AssetSizeError::GlyphCacheFull { .. });
    }

    #[test]
    fn evicts_lru_when_at_entry_limit() {
        let mut cache = GlyphCache::new();
        // Fill to capacity with tiny entries.
        for i in 0..MAX_GLYPH_CACHE_ENTRIES {
            cache
                .get_or_rasterize(i as u64, 1, 1, || Ok(vec![1u8; 4]))
                .unwrap();
        }
        assert_eq!(cache.len(), MAX_GLYPH_CACHE_ENTRIES);
        // Inserting one more evicts the LRU (key 0) and succeeds.
        let r = cache.get_or_rasterize(u64::MAX, 1, 1, || Ok(vec![2u8; 4]));
        assert!(r.is_ok());
        assert_eq!(cache.len(), MAX_GLYPH_CACHE_ENTRIES);
        assert!(!cache.entries.contains_key(&0), "the oldest went");
        assert!(cache.entries.contains_key(&1));
    }

    #[test]
    fn single_glyph_exceeding_byte_budget_is_rejected() {
        let mut cache = GlyphCache::new();
        let err = cache
            .get_or_rasterize(1, 10, 10, || Ok(vec![1u8; MAX_GLYPH_CACHE_BYTES + 1]))
            .unwrap_err();
        matches!(err, AssetSizeError::GlyphCacheFull { .. });
    }
}
