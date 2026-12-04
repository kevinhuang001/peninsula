# Module boundaries

A row lists the other workspace packages a production package may use. Cargo compiles and resolves the graph. The CI architecture check uses Cargo metadata to verify the resolved edges and rejects any graphics package reachable from Core or Contracts.

| Package | Allowed workspace dependencies |
| --- | --- |
| App | Core, Builtins, UI, Platform, SDK, Extension API, Contracts |
| Core | Extension API, SDK, Contracts |
| Builtins | Extension API, SDK, Platform, Contracts |
| UI | Contracts |
| Extension API | SDK, Contracts |
| SDK | Platform, Contracts |
| Platform | None |
| Contracts | None. Serde is its sole production dependency. |

Built-ins' rendering and notification integration tests use UI and Core as development dependencies. The production graph excludes those edges. A supplemental source check flags named imports from sibling built-in modules.

The app supplies native window handles and viewport state. The renderer accepts a declared view and emits a typed action. Data-source tasks and extension searches use host-supplied wake callbacks. They can execute without a graphics context.
