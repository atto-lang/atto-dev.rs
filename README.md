# atto-dev.rs

Experimental Rust component for fast, state-preserving development.

```sh
cargo run -p atto-dev -- plan --before examples/before.json --after examples/after.json
```

Compares bounded offline module manifests and computes reverse dependency closure
across both graphs. Code-only changes with identical declared ABI, state and topology
are candidates for incremental compilation, NOT authorization to patch a process.
ABI/state/topology/runtime changes and additions/removals block. Digests are supplied
by producers, not authenticated or recomputed from source. No compilation, watch,
runtime attachment, deployment or mutation occurs.

Exit 0: candidate or no change; 3: blocked plan (JSON); 2: invalid input or unsupported
operation (stderr). Build: cargo test --workspace. Proposed launcher route: atto dev
(distinct from existing atto develop); not registered yet.
