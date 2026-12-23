//! A list that holds its first item without memory of its own. Most lists of a node have one item, and a body has
//! many nodes (architecture, section 17, point 6).

pub(crate) enum Few<T> {
    One(Option<T>),
    Many(Vec<T>),
}

impl<T> Default for Few<T> {
    fn default() -> Self {
        Few::One(None)
    }
}

impl<T> Few<T> {
    /// One empty list for each node.
    pub(crate) fn lists(count: usize) -> Vec<Few<T>> {
        std::iter::repeat_with(Few::default).take(count).collect()
    }
    pub(crate) fn push(&mut self, item: T) {
        match self {
            Few::One(slot @ None) => *slot = Some(item),
            Few::One(Some(_)) => {
                let Few::One(Some(first)) = std::mem::take(self) else {
                    unreachable!("the list has one item")
                };
                *self = Few::Many(vec![first, item]);
            }
            Few::Many(items) => items.push(item),
        }
    }
    /// Keeps the memory of a longer list.
    pub(crate) fn clear(&mut self) {
        match self {
            Few::One(slot) => *slot = None,
            Few::Many(items) => items.clear(),
        }
    }
}

impl<T> std::ops::Deref for Few<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        match self {
            Few::One(slot) => slot.as_slice(),
            Few::Many(items) => items,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Few;

    #[test]
    fn a_list_keeps_the_order_of_its_items() {
        let mut list = Few::default();
        assert!(list.is_empty());
        for item in 0..3 {
            list.push(item);
            assert_eq!(list.last(), Some(&item));
        }
        assert_eq!(*list, [0, 1, 2]);
        list.clear();
        assert!(list.is_empty());
        list.push(7);
        assert_eq!(*list, [7]);
    }
}
