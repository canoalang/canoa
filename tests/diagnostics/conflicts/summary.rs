// Audit probe: body edits preserve Summary even when the required type fix changes.
fn main() {
    let summary = |text: &str| {
        canoa_check::lower_hir(canoa_base::FileId(10), text, &canoa_syntax::parse(text)).summary
    };
    let integer = summary("export const value = 40 + 2\n");
    let string = summary("export const value = \"a\" + \"b\"\n");
    assert_eq!(integer, string);
    println!("equal summaries: true");
}
