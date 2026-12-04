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
