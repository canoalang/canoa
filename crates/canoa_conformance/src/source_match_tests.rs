//! End-to-end source match coverage on every supported native profile.
use canoa_base::Target;

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for source matching"]
fn source_numeric_matches_run_on_all_native_profiles() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let mut case = crate::cases::load(&tests)
        .unwrap()
        .run
        .into_iter()
        .find(|case| case.name == "types/match-numeric")
        .expect("source matching corpus");
    case.id = "c0001".into();
    let printed = crate::compile::print_case(
        &case,
        &Target::ALL,
        crate::compile::build_options(crate::options::Mode::Normal),
    );
    crate::labeled_tests::run_profiles(
        "CANOA_SOURCE_MATCH_OUT",
        Target::ALL
            .into_iter()
            .zip(printed)
            .map(|(target, output)| {
                (
                    target,
                    output.unwrap_or_else(|error| panic!("{target:?}: {error}")),
                )
            })
            .collect(),
        case.expected_out
            .as_deref()
            .expect("independent expected output"),
    );
}
