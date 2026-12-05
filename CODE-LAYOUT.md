# Code layout and refactoring contract

Keep source files cohesive; aim for roughly 300–600 lines, review files above 800 lines, and normally split files above 1,000 lines. These are review thresholds, not a reason to introduce unnecessary abstractions.

- `world-kernel/src/lib.rs`: public state, action and result types, and canonical hashing.
- `lifecycle.rs`: constructors, snapshots and tick orchestration; the deterministic order of tick phases is a research invariant.
- `transport.rs`, `resources.rs`, `public_environment.rs`, `request_provenance.rs`, `actions.rs`: distinct world responsibilities.
- `organism-vm/src/program.rs`: graph and type validation and literal mutation; `execution.rs`: pure opcode execution and gas; `continuation.rs`: resumable execution and block transitions.
- Historical test suites may use topic files included from their original module or Cargo integration target to preserve shared private fixtures and exact test identities. New studies should use cohesive topic files rather than appending to an unrelated large file.

Do not change serialization, instruction costs, tick phase order, public paths, experiment parameters or assertions in a layout-only refactor. Do not rewrite historical evidence or advance scientific gates based on a refactor. Run workspace test compilation and focused native regression, preserving the established CI replay budget; add tests only for important uncovered behavior.

When adding production logic, prefer private modules and narrowly scoped visibility. Keep the public API at the existing crate paths.
