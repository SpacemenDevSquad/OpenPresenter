use crate::macros::macro_definition::MacroSymbol;

#[test]
fn every_macro_symbol_has_its_own_number() {
    for (index, symbol) in MacroSymbol::ALL.into_iter().enumerate() {
        assert_eq!(symbol.index(), index);
        assert_eq!(MacroSymbol::from_index(index), symbol);
    }
    assert_eq!(MacroSymbol::from_index(999), MacroSymbol::default());
}
