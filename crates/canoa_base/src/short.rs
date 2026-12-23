//! A list that holds its first items without memory of its own.

/// The parts of one node. Most nodes have at most three, and the passes ask for the parts of every node, so a list
/// of them allocates only for a longer one (architecture, section 17, point 6).
#[derive(Clone, Debug)]
pub struct Short<T> {
    first: [Option<T>; 3],
    rest: Vec<T>,
}

impl<T> Default for Short<T> {
    fn default() -> Self {
        Short {
            first: [None, None, None],
            rest: Vec::new(),
        }
    }
}

impl<T> Short<T> {
    pub fn one(item: T) -> Self {
        Short {
            first: [Some(item), None, None],
            rest: Vec::new(),
        }
    }
    pub fn two(first: T, second: T) -> Self {
        Short {
            first: [Some(first), Some(second), None],
            rest: Vec::new(),
        }
    }
    pub fn three(first: T, second: T, third: T) -> Self {
        Short {
            first: [Some(first), Some(second), Some(third)],
            rest: Vec::new(),
        }
    }
}

impl<T> FromIterator<T> for Short<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let mut items = items.into_iter();
        Short {
            first: std::array::from_fn(|_| items.next()),
            rest: items.collect(),
        }
    }
}

impl<T> IntoIterator for Short<T> {
    type Item = T;
    type IntoIter = std::iter::Chain<
        std::iter::Flatten<std::array::IntoIter<Option<T>, 3>>,
        std::vec::IntoIter<T>,
    >;
    fn into_iter(self) -> Self::IntoIter {
        self.first.into_iter().flatten().chain(self.rest)
    }
}

#[cfg(test)]
mod tests {
    use super::Short;

    #[test]
    fn a_list_keeps_its_items_in_order() {
        for count in 0..6 {
            let list: Short<_> = (0..count).collect();
            assert!(list.clone().into_iter().eq(0..count));
            assert!(list.into_iter().rev().eq((0..count).rev()));
        }
        assert!(Short::one(1).into_iter().eq([1]));
        assert!(Short::two(1, 2).into_iter().eq([1, 2]));
        assert!(Short::three(1, 2, 3).into_iter().eq([1, 2, 3]));
    }
}
