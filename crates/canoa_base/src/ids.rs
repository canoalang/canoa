use std::marker::PhantomData;

/// A typed index. `ids!` declares one.
pub trait Idx: Copy + Ord {
    fn new(index: usize) -> Self;
    fn index(self) -> usize;
}

/// Declares typed ids: `ids!(ExprId, LocalId);`.
#[macro_export]
macro_rules! ids {
    ($($name:ident),* $(,)?) => {$(
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        pub struct $name(pub u32);
        impl $crate::Idx for $name {
            fn new(index: usize) -> Self { $name(u32::try_from(index).expect("more than u32::MAX items")) }
            fn index(self) -> usize { self.0 as usize }
        }
    )*};
}

/// A vector indexed by a typed id. `push` returns the id of the new item.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IdVec<I, T> {
    items: Vec<T>,
    id: PhantomData<fn(I) -> I>,
}

impl<I: Idx, T> IdVec<I, T> {
    pub fn new() -> Self {
        IdVec {
            items: Vec::new(),
            id: PhantomData,
        }
    }
    pub fn push(&mut self, item: T) -> I {
        let id = I::new(self.items.len());
        self.items.push(item);
        id
    }
    /// `count` copies of one item.
    pub fn filled(count: usize, item: T) -> Self
    where
        T: Clone,
    {
        IdVec {
            items: vec![item; count],
            id: PhantomData,
        }
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.items.iter_mut()
    }
    pub fn iter(&self) -> impl Iterator<Item = (I, &T)> {
        self.items
            .iter()
            .enumerate()
            .map(|(index, item)| (I::new(index), item))
    }
}

impl<I: Idx, T> Default for IdVec<I, T> {
    fn default() -> Self {
        IdVec::new()
    }
}

impl<I: Idx, T> std::ops::Index<I> for IdVec<I, T> {
    type Output = T;
    fn index(&self, id: I) -> &T {
        &self.items[id.index()]
    }
}

impl<I: Idx, T> std::ops::IndexMut<I> for IdVec<I, T> {
    fn index_mut(&mut self, id: I) -> &mut T {
        &mut self.items[id.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::ids!(TestId);

    #[test]
    fn push_returns_the_id_of_the_item() {
        let mut items: IdVec<TestId, &str> = IdVec::default();
        assert!(items.is_empty());
        let a = items.push("a");
        let b = items.push("b");
        assert_eq!((a, b), (TestId(0), TestId(1)));
        assert_eq!(items.len(), 2);
        items[b] = "c";
        assert_eq!(items[a], "a");
        let all: Vec<_> = items.iter().collect();
        assert_eq!(all, [(TestId(0), &"a"), (TestId(1), &"c")]);
    }

    #[test]
    fn an_id_round_trips_its_index() {
        assert_eq!(TestId::new(7).index(), 7);
    }
}
