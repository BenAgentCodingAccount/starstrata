//! [`Cells`]: a list shared by every copy of it until one is changed.

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// A list, usually one entry per tile, that costs nothing to copy: copies
/// share it, and changing one gives that one its own first. Used as the
/// `Vec` it holds.
///
/// Sharing also says cheaply that nothing changed ([`Self::same`]), which
/// is how the renderer knows it can use last frame's work again.
#[derive(Debug)]
pub struct Cells<T>(Arc<Vec<T>>);

impl<T> Cells<T> {
    /// Whether these are one and the same list, so surely equal. Lists made
    /// apart are not, even with equal entries.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || (self.0.is_empty() && other.0.is_empty())
    }
}

impl<T: PartialEq> Cells<T> {
    /// Share `old`'s list if it is equal, so that [`Self::same`] says so.
    pub fn share(&mut self, old: &Self) {
        if self == old {
            *self = old.clone();
        }
    }
}

impl<T: PartialEq> PartialEq for Cells<T> {
    fn eq(&self, other: &Self) -> bool {
        self.same(other) || self.0 == other.0
    }
}

impl<T: Eq> Eq for Cells<T> {}

impl<T> Clone for Cells<T> {
    fn clone(&self) -> Self {
        Cells(Arc::clone(&self.0))
    }
}

impl<T> Default for Cells<T> {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl<T> From<Vec<T>> for Cells<T> {
    fn from(list: Vec<T>) -> Self {
        Cells(Arc::new(list))
    }
}

impl<T> From<Arc<Vec<T>>> for Cells<T> {
    fn from(list: Arc<Vec<T>>) -> Self {
        Cells(list)
    }
}

impl<T> FromIterator<T> for Cells<T> {
    fn from_iter<I: IntoIterator<Item = T>>(list: I) -> Self {
        Vec::from_iter(list).into()
    }
}

impl<T> Deref for Cells<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T: Clone> DerefMut for Cells<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        Arc::make_mut(&mut self.0)
    }
}

impl<'a, T> IntoIterator for &'a Cells<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_the_same_until_it_is_changed() {
        let a: Cells<u8> = vec![1, 2, 3].into();
        let mut b = a.clone();
        assert!(a.same(&b));
        b[1] = 9;
        assert!(!a.same(&b));
        assert_eq!((a[1], b[1]), (2, 9), "the other keeps its own");
        let equal: Cells<u8> = vec![1, 2, 3].into();
        assert!(a == equal && !a.same(&equal), "made apart");
        b.share(&a);
        assert!(!b.same(&a) && b[1] == 9, "unequal lists stay apart");
        let mut shared = equal;
        shared.share(&a);
        assert!(shared.same(&a));
        assert!(
            Cells::<u8>::default().same(&Vec::new().into()),
            "both empty"
        );
    }
}
