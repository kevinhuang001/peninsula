# Extension and platform services

Extensions implement the in-process runtime interfaces from `peninsula-extension` and publish descriptors, views, actions and notifications through Contracts. App performs composition and registers the Core data-source catalog alongside built-ins. Built-ins call shared services instead of importing other extensions' internal types.

An extension context exposes its SDK capabilities and scoped scheduling. The host context creates and cancels task scopes and drains scheduled commands. This in-process API organizes ownership and cancellation. Extensions still run with the host process's permissions.

Platform owns the native reader, startup backends, process launching and single-instance guard. RSS and Mail construct their own sanitized documents and pass them to the same reader. macOS uses the existing AppKit/WebKit window, while other platforms keep the external browser path. Media and hardware adapters specific to one extension remain alongside it.

The root package still produces `target/release/island-lab` or `target/release/island-lab.exe`. Release artifact names, bundle locations, installer resources and signing workflows remain the existing ones.
