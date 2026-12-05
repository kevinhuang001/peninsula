# Peninsula architecture

The `peninsula` package under `apps/peninsula` builds the `island-lab` desktop binary. The application composes the extension host, notification manager, data sources and egui surfaces. The seven library crates each own a narrower part of the program.

| Package | Owns |
| --- | --- |
| `peninsula-contracts` | Extension IDs, actions, events, contributions, schema, notification data, mascot state and declarative views |
| `peninsula-extension` | In-process runtime and presentation-provider traits |
| `peninsula-sdk` | Scoped tasks, path conventions, storage, secrets, HTTP, process execution and worker utilities |
| `peninsula-core` | Extension registry and execution, settings, notifications, mascot motion, data-source refresh and persistence |
| `peninsula-ui` | Declarative layout, rendering, interaction, typography, icons and textures |
| `peninsula-builtins` | Feature implementations and their private state |
| `peninsula-platform` | Cross-platform process launching, reader windows, startup and single-instance locking |

- [Package dependencies and checks](module-boundaries.md)
- [Runtime ownership and wakeups](runtime.md)
- [Settings and persistence](settings.md)
- [Extension and native services](extension-platform.md)
- [Data-source format](datasource.md)
- [Phase III layout and cleanup audit](phase-3-refactoring.md)
- [Historical Phase II audit](../adr/phase-2-refactoring.md)

Run the application with `cargo run -p peninsula --locked` and test all packages with `cargo test --workspace --locked`.
