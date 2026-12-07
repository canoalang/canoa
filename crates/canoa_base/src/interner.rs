use rustc_hash::FxHashMap;

/// A name, interned in the `Interner` of one file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Symbol(pub u32);

/// One for each file. Data that crosses a file border holds `Box<str>`, never a `Symbol`.
#[derive(Clone, Default, Debug)]
pub struct Interner {
    map: FxHashMap<Box<str>, Symbol>,
    names: Vec<Box<str>>,
}

impl Interner {
    pub fn intern(&mut self, name: &str) -> Symbol {
        if let Some(&symbol) = self.map.get(name) {
            return symbol;
        }
        let symbol = Symbol(u32::try_from(self.names.len()).expect("more than u32::MAX names"));
        self.names.push(name.into());
        self.map.insert(name.into(), symbol);
        symbol
    }
    pub fn lookup(&self, name: &str) -> Option<Symbol> {
        self.map.get(name).copied()
    }
    pub fn name(&self, symbol: Symbol) -> &str {
        &self.names[symbol.0 as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_count_in_the_order_of_first_use() {
        let mut names = Interner::default();
        let total = names.intern("total");
        let limit = names.intern("limit");
        assert_eq!((total, limit), (Symbol(0), Symbol(1)));
        assert_eq!(names.intern("total"), total);
        assert_eq!(names.lookup("limit"), Some(limit));
        assert_eq!(names.lookup("other"), None);
        assert_eq!(names.name(limit), "limit");
    }
}
