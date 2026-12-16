use canoa_ir::Proof;
use interval_proof_lab::kernels;

#[test]
fn eight_kernel_marks_follow_analysis_rather_than_legacy_proof_comments() {
    let kernels = kernels::all();
    assert_eq!(
        kernels.iter().map(|kernel| kernel.name).collect::<Vec<_>>(),
        [
            "sum", "sumBytes", "dot", "fib", "sieve", "format", "bsearch", "matmul"
        ]
    );
    let mut operations = std::collections::BTreeMap::new();
    for kernel in kernels {
        let analysis = kernel.analyze();
        for (id, operation) in analysis.evaluation.operations {
            assert!(operations.insert(id, operation.mark).is_none());
        }
        let bounds = match kernel.name {
            "dot" | "bsearch" => 2,
            "sieve" | "matmul" => 3,
            _ => 0,
        };
        assert_eq!(analysis.evaluation.bounds_checks, bounds, "{}", kernel.name);
    }
    for id in [
        "sum.add",
        "dot.add",
        "dot.mul",
        "fib.add",
        "sieve.length",
        "sieve.square",
        "sieve.test",
        "format.add",
        "format.mul",
    ] {
        assert_eq!(operations[id].proof, Proof::Checked, "{id}");
    }
    for id in [
        "sumBytes.add",
        "fib.n1",
        "fib.n2",
        "sieve.j",
        "sieve.count.add",
        "bsearch.mid",
    ] {
        assert_eq!(operations[id].proof, Proof::In53, "{id}");
    }
    for id in ["sieve.i", "bsearch.sub", "bsearch.div", "bsearch.next"] {
        assert_eq!(operations[id].proof, Proof::In32, "{id}");
    }
    assert_eq!(operations["format.rem"].proof, Proof::NoCheck);
    assert!(!operations["format.rem"].zero_test);
    for array in ["a", "b", "c"] {
        for op in ["add", "mul"] {
            let mark = &operations[&format!("matrix.{array}.{op}")];
            assert_eq!(mark.proof, Proof::Index);
            assert!(mark.in_index);
        }
    }
    assert_eq!(operations.len(), 26);
}

#[test]
fn committed_marks_are_reproducible() {
    assert_eq!(kernels::snapshot(), include_str!("../marks.txt"));
}

#[test]
fn binary_search_driver_has_an_independent_bounded_hit_counter() {
    let analysis = kernels::bsearch_driver().analyze();
    assert_eq!(analysis.evaluation.operations.len(), 1);
    // The emitted addition reads H up to LEN, so its R can reach 2^31.
    assert_eq!(
        analysis.evaluation.operations["bsearch.hits"].mark.proof,
        Proof::In53
    );
    assert_eq!(analysis.evaluation.bounds_checks, 0);
}

#[test]
fn native_counterexample_marks_come_from_guarded_flow_and_effect_order() {
    let mut operations = std::collections::BTreeMap::new();
    for case in kernels::edge_cases() {
        let analysis = case.analyze();
        assert_eq!(analysis.evaluation.bounds_checks, 1);
        operations.extend(analysis.evaluation.operations);
    }
    assert_eq!(operations.len(), 9);
    for id in [
        "edge.sum",
        "edge.scaled",
        "edge.compound",
        "edge.matrix.add",
        "edge.matrix.mul",
    ] {
        assert_eq!(operations[id].mark.proof, Proof::Index, "{id}");
    }
    for id in ["edge.inner", "edge.put", "edge.borrow", "edge.side"] {
        assert_eq!(operations[id].mark.proof, Proof::Checked, "{id}");
    }
    assert!(operations.values().all(|operation| operation.mark.in_index));
}
