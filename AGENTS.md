# Peninsula repository instructions

- Build and run the `peninsula` package in `apps/peninsula`. The distributed binary remains `island-lab`. Keep the workspace manifest and lockfile at the root.
- Organize application code by capsule, window, widgets, runtime and surfaces. Use crate-root modules directly and keep native handle operations in Platform.
- Keep unit tests that need private access near the module. Use package `tests/` for public behavior across modules or packages.

- Keep every tracked hand-written source, test, development script and workflow at or below 500 physical lines. Run the file-length check when moving or adding code.
- Keep `peninsula-contracts` independent of GUI libraries and higher layers. Define shared IDs, commands, descriptors and serializable views there.
- Keep `peninsula-core` headless. Core owns the runtime, committed configuration and persisted state. App adapts Core's data and wake callbacks to egui.
- Put egui drawing, reusable styling and texture handling on the presentation side. UI may use Contracts. UI may use a platform service only when it needs a native implementation.
- Built-ins may use Contracts, Extension API, SDK and Platform. Use shared SDK or platform helpers for cross-extension capabilities. Keep integration-only dependencies in dev dependencies.
- Keep one owner for each piece of mutable state. Give each extension its lifecycle, generation and tasks in one instance. Advance revisions and schedule work only when the relevant state changes.
- Keep the existing settings formats, identifiers, signing paths and application behavior. Remove superseded implementations, compatibility wrappers and migration-only paths. Record the existing data that requires any retained compatibility and the conditions for removing it.
- Add targeted regression coverage when changing state transitions, persistence, scheduling or UI interaction. Address lint findings at their source.
- Run `cargo fmt --all -- --check`, `cargo test --workspace --locked`, `cargo clippy --workspace --locked --all-targets -- -D warnings`, `python3 scripts/quality/check_file_length.py`, and `python3 scripts/quality/check_architecture.py` before delivery.
