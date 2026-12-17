# Test blocks

Run `canoa test` here to check all four configured targets, or `canoa test --target ts`
for Node alone. Each native target needs its compiler/build tool installed. The
runner compares test results and printed output across targets.

Tests can use private declarations. They run in module-path order, then source
order. Module state is retained between successful tests and direct assertion
failures. A trap ends that native process; the runner starts the next test with
fresh state. A direct failed assertion skips the rest of its test and continues
without restarting. This example keeps every assertion successful.

`canoa run --target ts` prints `Canoa tests` and never runs the test blocks.
The test program has its own entry and never calls `main`.

A test that prints its own protocol line (`ok <name>` or `FAILED <name>: ...`)
can confuse the protocol reader. A test that never ends has no runner timeout
in version 0.1.
