//! The capability table of TGT7 in code (`toolchain/ir.md`, section 11.2).

use canoa_base::Target;

/// One row of the capability table (section 11.1). A `bool` is true where the target prints the form.
pub struct Caps {
    pub target: Target,
    pub match_value: MatchValue,       // row 1
    pub exit_in_expr: bool,            // row 2
    pub nested_patterns: bool,         // row 3
    pub place_before_value: bool,      // row 4
    pub fields_in_written_order: bool, // row 5
    pub native_try: bool,              // row 6
    pub mut_value: MutValue,           // row 7
    pub default_params: DefaultParams, // row 8
    pub string_patterns: bool,         // row 9
    pub native_if: bool,               // row 10
    pub copy: CopyForm,                // row 11
    pub derives: Derives,              // row 12
    pub old_value_first: bool,         // row 13
    pub store_check_after_value: bool, // row 14
    pub mut_check_after_args: bool,    // row 15
    pub cell_reads_in_writes: bool,    // row 16
    pub copy_in_out: bool,             // row 17
    pub template_value: TemplateValue, // row 18
    pub append_forms: bool,            // row 19
    pub reads_operand_twice: bool,     // row 20
    pub code_after_never: bool,        // row 21
    pub unused_private_items: bool,    // row 22
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MatchValue {
    Nowhere,
    WholeValue,
    Anywhere,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MutValue {
    Native,
    StoreBack,
    StoreBackStringBuilder,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DefaultParams {
    None,
    NotOptional,
    All,
}

/// Row 18. `StringAndIntHoles` (Swift): a template value only when every hole is a `string` or an `int`, whose
/// text in Swift interpolation is the Canoa text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TemplateValue {
    StringAndIntHoles,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyForm {
    Function,
    Clone,
    Implicit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Derives {
    None,
    Rust,
    Swift,
}

pub static TS: Caps = Caps {
    target: Target::Ts,
    match_value: MatchValue::Nowhere,
    exit_in_expr: false,
    nested_patterns: false,
    place_before_value: true,
    fields_in_written_order: false,
    native_try: false,
    mut_value: MutValue::StoreBack,
    default_params: DefaultParams::NotOptional,
    string_patterns: true,
    native_if: false,
    copy: CopyForm::Function,
    derives: Derives::None,
    old_value_first: true,
    store_check_after_value: false,
    mut_check_after_args: false,
    cell_reads_in_writes: true,
    copy_in_out: false,
    template_value: TemplateValue::All,
    append_forms: false,
    reads_operand_twice: false,
    code_after_never: true,
    unused_private_items: false,
};

pub static RUST: Caps = Caps {
    target: Target::Rust,
    match_value: MatchValue::Anywhere,
    exit_in_expr: true,
    nested_patterns: true,
    place_before_value: false,
    fields_in_written_order: true,
    native_try: true,
    mut_value: MutValue::Native,
    default_params: DefaultParams::None,
    string_patterns: true,
    native_if: true,
    copy: CopyForm::Clone,
    derives: Derives::Rust,
    old_value_first: false,
    store_check_after_value: true,
    mut_check_after_args: false,
    cell_reads_in_writes: false,
    copy_in_out: false,
    template_value: TemplateValue::All,
    append_forms: true,
    reads_operand_twice: false,
    code_after_never: false,
    unused_private_items: true,
};

pub static SWIFT: Caps = Caps {
    target: Target::Swift,
    match_value: MatchValue::WholeValue,
    exit_in_expr: false,
    nested_patterns: true,
    place_before_value: true,
    fields_in_written_order: false,
    native_try: false,
    mut_value: MutValue::Native,
    default_params: DefaultParams::All,
    string_patterns: false,
    native_if: true,
    copy: CopyForm::Implicit,
    derives: Derives::Swift,
    old_value_first: false,
    store_check_after_value: false,
    mut_check_after_args: true,
    cell_reads_in_writes: true,
    copy_in_out: false,
    template_value: TemplateValue::StringAndIntHoles,
    append_forms: true,
    reads_operand_twice: false,
    code_after_never: false,
    unused_private_items: true,
};

pub static KOTLIN: Caps = Caps {
    target: Target::Kotlin,
    match_value: MatchValue::Anywhere,
    exit_in_expr: true,
    nested_patterns: false,
    place_before_value: true,
    fields_in_written_order: true,
    native_try: false,
    mut_value: MutValue::StoreBackStringBuilder,
    default_params: DefaultParams::All,
    string_patterns: true,
    native_if: false,
    copy: CopyForm::Function,
    derives: Derives::None,
    old_value_first: true,
    store_check_after_value: false,
    mut_check_after_args: false,
    cell_reads_in_writes: true,
    copy_in_out: false,
    template_value: TemplateValue::All,
    append_forms: true,
    reads_operand_twice: false,
    code_after_never: true,
    unused_private_items: true,
};

/// The row of a target.
pub fn caps(target: Target) -> &'static Caps {
    match target {
        Target::Ts => &TS,
        Target::Rust => &RUST,
        Target::Swift => &SWIFT,
        Target::Kotlin => &KOTLIN,
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    /// One line of the table of section 11.1: the cells of rows 1 to 22, `+` for a `bool` that is true.
    fn row(c: &Caps) -> String {
        let flag = |b: bool| if b { "+" } else { "-" };
        let cells = [
            format!("{:?}", c.match_value),
            flag(c.exit_in_expr).into(),
            flag(c.nested_patterns).into(),
            flag(c.place_before_value).into(),
            flag(c.fields_in_written_order).into(),
            flag(c.native_try).into(),
            format!("{:?}", c.mut_value),
            format!("{:?}", c.default_params),
            flag(c.string_patterns).into(),
            flag(c.native_if).into(),
            format!("{:?}", c.copy),
            format!("{:?}", c.derives),
            flag(c.old_value_first).into(),
            flag(c.store_check_after_value).into(),
            flag(c.mut_check_after_args).into(),
            flag(c.cell_reads_in_writes).into(),
            flag(c.copy_in_out).into(),
            format!("{:?}", c.template_value),
            flag(c.append_forms).into(),
            flag(c.reads_operand_twice).into(),
            flag(c.code_after_never).into(),
            flag(c.unused_private_items).into(),
        ];
        format!("{:?}: {}\n", c.target, cells.join(" "))
    }

    #[test]
    fn each_row_belongs_to_its_target() {
        for target in Target::ALL {
            assert_eq!(caps(target).target, target);
        }
    }

    #[test]
    fn the_rows_hold_the_cells_of_the_table() {
        let table: String = Target::ALL
            .into_iter()
            .map(|target| row(caps(target)))
            .collect();
        expect![[r#"
            Ts: Nowhere - - + - - StoreBack NotOptional + - Function None + - - + - All - - + -
            Rust: Anywhere + + - + + Native None + + Clone Rust - + - - - All + - - +
            Swift: WholeValue - + + - - Native All - + Implicit Swift - - + + - StringAndIntHoles + - - +
            Kotlin: Anywhere + - + + - StoreBackStringBuilder All + - Function None + - - + - All + - + +
        "#]]
        .assert_eq(&table);
    }
}
