# Phase III refactoring

Phase III starts at `62e3972923fae3c37e9e18c6f8ef50ff3c29b855`, the head of PR #34. PR #35 targets the Phase II branch so its diff covers this phase. The application keeps the installed `island-lab` binary name, bundle identifiers, startup entries, single-instance keys and existing data locations.

## Project layout

| Before | Now |
| --- | --- |
| Root application package | `apps/peninsula`, with a virtual workspace and one root lockfile |
| `peninsula-{core,extension,ui,builtins}/src/<crate-name>/` | Each library declares its modules in `src/lib.rs` |
| App's flat state, input, widget and surface modules | `app/capsule`, `app/window`, `app/widgets`, `app/surfaces`, `app/frame`, `app/runtime` |
| Core registry, catalog and host in separate top-level modules | `peninsula-core/src/extensions` |
| UI palette, typography and icons at the crate root | `theme`, `assets` and `renderer` |
| SDK task, process, worker, HTTP and secrets modules at the crate root | `execution`, `network` and `security` |
| Builtin registration and common UI descriptions in the crate root | `registry` and `shared` |
| App-only native Windows manifest under shared assets | `apps/peninsula/assets/windows` |
| One flat scripts directory | `scripts/quality`, `scripts/release`, `scripts/install`, `scripts/demo` |
| App rendering checks as private unit modules | `apps/peninsula/tests` using public integration contracts |

The [dependency rules](module-boundaries.md) describe the production Cargo graph. The Core and Builtins production graphs contain no egui stack. Builtins rasterize SVGs with the existing `resvg` engine and provide straight RGBA to the renderer. Code specific to a single extension stays inside that extension. Weather's runtime and forecast modules remain children of its extension implementation because they access its private lifecycle and presentation state.

`ApplicationRuntime` owns task deadlines, execution order, data-source commands, notification acceptance and alert transitions. The frame supplies wake callbacks and handles viewport input. The data-source editor receives read-only snapshots and returns typed edit commands. The Core extension host owns extension lifecycle, active tasks, committed settings and effective values. Application preferences own appearance and contribution switches. Settings controls queue edits by owner, and the application refreshes a single edited value set after a save. Registry revisions trigger a catalog refresh when descriptors change.

Platform accepts raw-window-handle's typed window handles. The app still converts egui coordinates and dispatches native input events. The shared reader accepts generic documents and owns its native window or temporary browser file. The app and extensions continue sanitizing or formatting their own content.

## Removal ledger

| Removed item | Reason and replacement | Data impact | Verification |
| --- | --- | --- | --- |
| Four crate wrapper directories, wildcard forwarding roots and local aliases of dependency crates | Direct module declarations and crate paths | Source paths only | Cargo checks and layout gate |
| Root application package `island-lab` | Development package is `peninsula`, with an explicit `island-lab` binary target | Installer, executable and user state identities are stable | Workspace build and release path review |
| `SdkContext` and its `sdk()` accessor | `ExtensionContext` owns scoped tasks and storage directly | Task keys, extension IDs and file layouts are unchanged | SDK task, storage and extension lifecycle tests |
| Unused SDK auth, cache, settings accessor, translation, resource-ID and platform-enum wrappers | No workspace callers. Active features use the common store, HTTP client and native platform services | Existing storage and secret files are left intact | Call site audit and workspace tests |
| Action dispatcher and notification action log | Two in-memory logs accumulated actions without a production reader. Dispatch goes through the runtime and notification acknowledgement remains in Core | Saved notification records are unchanged | Notification persistence and action tests. Removed one test specific to the unused action history |
| Bulk settings application to every extension and consumer | The settings UI queues edits by owner and the host reconciles only that owner | Current configuration formats are unchanged | Settings UI, contribution and existing-data tests |
| `ReaderFile::Article` and `ReaderFile::Email`, Builtins' unused direct WebKit dependency | The shared reader accepts titles, HTML and base URLs for any document | Temporary files only | App integration tests and native target compilation |
| Builtins' production egui dependencies | Shared SVG rasterization uses the engine already used by egui's SVG loader | Raster images remain available to the same views | Alpha/aspect-ratio regression test and production Cargo dependency check |
| Old Capsule accent plan, settings V3 plan and Extension Platform V2 architecture draft | Current architecture pages follow the code. Phase II metrics are archived in `docs/adr` | Documentation only | Active links and path audit |

The audit found no active historical migration pipeline to delete. Schema-version checks, input defaults and serialized fields still used by current configurations remain in place. Linux app preferences still use the established `$HOME/.config/island-lab/preferences.conf` location. Core settings and data roots continue to honor their existing XDG variables. The compatibility for these actively used data locations belongs to the product identity.

## Measured change

| Metric | Phase II | Phase III |
| --- | ---: | ---: |
| Cargo packages | 8 | 8 |
| Tracked Rust files | 380 | 385 |
| Physical Rust lines | 56,496 | 56,525 |
| Longest Rust file | 490 | 490 |
| Tracked Rust files above 500 lines | 0 | 0 |
| Redundant top-level crate wrapper directories | 4 | 0 |
| Explicit public Rust declarations and re-exports | 1,634 | 1,599 |
| Retained action-history implementations without a production reader | 2 | 0 |
| Audited production dependencies between built-ins | 0 | 0 |
| Linux workspace tests | 378 | 378 |
| Workspace Strict Clippy findings | 0 | 0 |

Counts use Git-tracked `.rs` files and their physical lines. The public declaration count is lexical and includes declarations inside private modules. It does not count each symbol imported by a grouped `pub use` or imply external crate visibility. The new SVG test replaces the test for the unused action history in the Linux total. The source import checker covers explicit paths, imports, groups, aliases and re-exports. It does not resolve macro expansion, glob-imported bindings or conditional shadowing.

## Verification

The single-instance guard explicitly releases the lock on normal teardown even if a forked child still has a descriptor copy. A separate-process test still verifies that the operating system releases the lock after a process exits without destructors.

- `cargo fmt --all -- --check`
- `cargo check --workspace --locked --all-targets`
- `cargo clippy --workspace --locked --all-targets -- -D warnings`
- `cargo test --workspace --locked`
- `cargo test -p peninsula-contracts --locked` and `cargo test -p peninsula-core --locked`
- `cargo tree --locked -p peninsula-core -e normal` and `cargo tree --locked -p peninsula-builtins -e normal`
- `python3 scripts/quality/check_file_length.py`, `python3 scripts/quality/check_architecture.py` and `python3 -m unittest discover -s scripts/quality`
- `cargo build --release --locked -p peninsula`

The [PR verification report](https://github.com/kevinhuang001/peninsula/pull/35) records the results for the final commit. Native desktop interactions, actual login-triggered startup, signed installers and publication require separate validation on the corresponding systems.
