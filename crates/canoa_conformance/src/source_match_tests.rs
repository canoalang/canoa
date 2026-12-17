//! End-to-end source match coverage on every supported native profile.
use canoa_base::Target;

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for source matching"]
fn source_numeric_matches_run_on_all_native_profiles() {
    run_source_profiles("types/match-numeric", "CANOA_SOURCE_MATCH_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for source bindings"]
fn source_match_bindings_run_on_all_native_profiles() {
    run_source_profiles("types/match-bindings", "CANOA_BIND_MATCH_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for enum matching"]
fn source_enum_matches_run_on_all_native_profiles() {
    run_source_profiles("types/match-enum", "CANOA_ENUM_MATCH_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for imported enum matching"]
fn source_enum_import_matches_run_on_all_native_profiles() {
    run_source_profiles("types/match-enum-import", "CANOA_ENUM_IMPORT_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for whole-value matching"]
fn source_whole_matches_run_on_all_native_profiles() {
    run_source_profiles("types/match-whole", "CANOA_WHOLE_MATCH_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for structural matching"]
fn source_structural_matches_run_on_all_native_profiles() {
    run_source_profiles("types/match-structural", "CANOA_STRUCT_MATCH_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for binding alternatives"]
fn source_alternative_matches_run_on_all_native_profiles() {
    run_source_profiles("types/match-alternatives", "CANOA_OR_MATCH_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for source payloads"]
fn source_payload_matches_run_on_all_native_profiles() {
    run_source_profiles("types/match-payload", "CANOA_SOURCE_PAYLOAD_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for imported source payloads"]
fn source_payload_import_matches_run_on_all_native_profiles() {
    run_source_profiles(
        "types/match-payload-import",
        "CANOA_SOURCE_PAYLOAD_IMPORT_OUT",
    );
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for variant narrowing"]
fn source_variant_narrowing_runs_on_all_native_profiles() {
    run_source_profiles("types/narrow-payload", "CANOA_VARIANT_SOURCE_OUT");
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for payload mutation"]
fn source_payload_mutation_runs_on_all_native_profiles() {
    run_source_profiles("types/mutate-payload", "CANOA_PAYLOAD_MUTATION_OUT");
}

fn run_source_profiles(name: &str, out_var: &str) {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let mut case = crate::cases::load(&tests)
        .unwrap()
        .run
        .into_iter()
        .find(|case| case.name == name)
        .expect("source matching corpus");
    case.id = "c0001".into();
    let printed = crate::compile::print_case(
        &case,
        &Target::ALL,
        crate::compile::build_options(crate::options::Mode::Normal),
    );
    crate::labeled_tests::run_profiles(
        out_var,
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
