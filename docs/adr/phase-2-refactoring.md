# Peninsula Phase II architecture refactor

## Baseline audit

Baseline commit: `fa3e85b7ff006862fe33743afdf9d349cc8297cf`. The Git-tracked Rust tree had 358 files and 55,567 physical lines. The longest file was 488 lines. No file exceeded the source limit. Cargo contained one package. The Linux baseline ran 373 tests with zero failures. PR #33 passed the macOS, Windows and Ubuntu CI matrix.

The checked-out platform adapters cover macOS AppKit/WebKit, Windows Win32 and COM, and Linux X11/Wayland and D-Bus. The existing CI matrix builds/tests on all three operating systems. Release builds use the root binary, a separate macOS signing and bundle step, Windows installer resources and signing, and Linux packaging.

| Area | Baseline ownership or dependency |
| --- | --- |
| App | `IslandApp` directly holds service runtimes, UI editing state, window input and geometry, capsule animation, notification surfaces and view measurements. |
| Extension host | Runtime instances share positional indices with lifecycle state, generation, timestamps, owned tasks and active contribution state. The host also holds settings, searches, prompts and caches. |
| Data sources | The manager owns definitions, the request queue, persisted state, contribution switches and egui texture handles. Request completion calls egui. |
| Settings | The application stores editable extension and contribution snapshots while the host owns committed and effective values. Reads and writes run from frame update. |
| UI contracts | `extension` and `ui::declarative` depend on each other. Extension descriptors reference Core mascot types. |
| SDK | The SDK wraps an extension context and uses a Core process helper. The extension context depends on SDK task scopes. |
| Built-ins | Mail imports the RSS reader. Download imports formatting from Performance. Built-ins use Core workers and register the Core data-source catalog. |
| Rendering | The renderer imports App icons and invokes the Core mascot painter. Some Core tests exercise egui directly. |
| Frame work | Data-source contributions, icons and configuration are synchronized on every frame, with additional configuration work after settings rendering. |

## Implementation and verification

This section records each accepted boundary and the checks performed against it.

- Shared contracts moved to a separately compiled Cargo package. Its production dependency is Serde. Runtime traits and the extension registry remain outside the contracts package.

- Core data-source requests and extension searches enqueue results and invoke application wake callbacks. The application owns source and preview textures. Mascot rendering lives in UI and motion state lives in Core.
- Each extension instance owns its lifecycle, generation, task keys, active contributions and update timestamps. The host groups contribution runtime, settings, search jobs, prompts and presentation caches.
- Application runtime, capsule, window and surface state have distinct owners. Settings drafts are submitted on editor changes. Revisions gate catalog, icon, contribution and settings synchronization. Market rebuilds dynamic descriptors when its watchlist revision changes.
- Extension context and host task management have separate interfaces in SDK. Native reader, startup, process and single-instance services share the Platform crate. RSS and Mail supply their own document content.
- The workspace keeps the root binary and one lockfile. The quality job activates the file limit, Cargo dependency checks, rustfmt and strict Clippy. The native Release workflow explicitly builds the root package.

## Before and after

| Metric | Baseline | Phase II |
| --- | ---: | ---: |
| Tracked Rust files | 358 | 380 |
| Physical Rust lines | 55,567 | 56,496 |
| Longest tracked source | 488 | 490 |
| Tracked sources above 500 lines | 0 | 0 |
| Cargo packages | 1 | 8 |
| Extension host direct fields | 29 | 15 |
| App direct fields | 33 | 9 |
| Parallel indexed extension state arrays | 5 | 0 |
| Direct runtime dependencies between built-ins identified in the audit | 2 | 0 |
| Automated Linux tests | 373 | 378 |

The architecture gate reports zero forbidden production package dependencies. The baseline was one Cargo package. The audit records its source-level dependencies above. The five inspected idle-frame paths for icon registration, descriptor rebuilding, application of source settings, contribution settings reads and contribution settings writes are gated by revisions or editor changes.

## Validation

- Linux workspace: `cargo check --workspace --locked --all-targets`, `cargo test --workspace --locked`, `cargo fmt --all -- --check` and `cargo clippy --workspace --locked --all-targets -- -D warnings`.
- Package boundaries: `python3 scripts/check_architecture.py` and `cargo tree --locked -p peninsula-core -e normal`. No eframe, egui or renderer package appears in the Core tree.
- Source lengths: `python3 scripts/check_file_length.py`.
- A release build found that egui's alignment inspector is compiled only with debug assertions. The frame now guards that access accordingly. Signing and publish steps require the release credentials and are outside PR CI.
- Idle CPU and native repaint frequency require a measured desktop session. The changes above describe the paths exercised by tests and review. Native manual interaction and signing results should be recorded when exercised.
