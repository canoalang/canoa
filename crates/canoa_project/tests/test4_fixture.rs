//! The benchmark's shape is part of TEST4, independent of currently gated language features.
#[path = "../benches/support/fixture.rs"]
mod fixture;

#[test]
fn seed_one_fixture_has_the_required_rich_declarations_and_exact_line_counts() {
    let full = fixture::generate(false);
    let repeated = fixture::generate(false);
    assert_eq!(full.modules, repeated.modules);
    assert_eq!(full.modules.len(), 500);
    let mut total = 0;
    for (module, (path, text)) in full.modules.iter().enumerate() {
        let groups = if module == 0 { 10 } else { 1 };
        assert_eq!(path, &format!("src/m{module:03}.cn"));
        assert_eq!(text.matches("export type ").count(), groups * 2);
        assert_eq!(text.matches("export enum ").count(), groups * 2);
        assert_eq!(text.matches("let state").count(), groups);
        for form in [
            "export fn ",
            "for (const element",
            "match (event)",
            "const step = (x: int)",
            "const label = `",
        ] {
            assert_eq!(text.matches(form).count(), groups * 10, "{path}: {form}");
        }
        let count = if module == 0 {
            2000
        } else {
            196 + usize::from(module <= 196)
        };
        assert_eq!(text.lines().count(), count);
        assert_eq!(
            text.lines().filter(|line| *line == "// pad").count(),
            usize::from((1..=196).contains(&module))
        );
        if module > 0 {
            let import = text.lines().next().unwrap();
            let prior: usize = import
                .split_once("from \"./m")
                .unwrap()
                .1
                .trim_end_matches('"')
                .parse()
                .unwrap();
            assert!(prior < module, "{path}: {import}");
        }
        total += count;
    }
    assert_eq!(total, 100000);
    assert_eq!(full.edited.lines().count(), 2000);
    assert_eq!(full.edited.matches("state0 + value + 1").count(), 1);
    assert_ne!(full.edited, full.modules[0].1);
}

#[test]
fn admitted_subset_is_explicit_and_keeps_the_other_required_features() {
    let subset = fixture::generate(true);
    for (module, (_, text)) in subset.modules.iter().enumerate() {
        let groups = if module == 0 { 10 } else { 1 };
        assert!(!text.contains("let state"));
        assert!(!text.contains("const step"));
        assert_eq!(text.matches("const state").count(), groups);
        assert_eq!(text.matches("const increment = ").count(), groups * 10);
        assert_eq!(text.matches("match (event)").count(), groups * 10);
    }
    assert_eq!(subset.edited.lines().count(), 2000);
}
