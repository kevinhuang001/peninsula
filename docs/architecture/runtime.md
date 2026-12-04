# Runtime and presentation

`ExtensionManager` routes calls in registry order. Each `ExtensionInstance` owns the implementation, lifecycle state, generation, last update, scheduled task keys and active contribution values. Contribution runs track their own task context and generation. The host reconciles dynamic descriptors with the persisted catalog and invalidates affected views on changes.

The prompt queue owns the active deadline and pending prompts. It pauses when the capsule surface is hidden, resumes with the remaining time, and removes prompts from stopped owners. Widget and capsule caches retain their existing expiry and invalidation rules.

The app groups capsule, window and surface presentation by domain. `ApplicationRuntime` owns task scheduling, source updates and notification acceptance. The data-source view reads snapshots and submits typed edits, and the Notification Center requests targeted acknowledgement and presentation operations. Settings, Dashboard and the data-source viewport retain their existing open state and focus rules. The frame preserves the order of runtime updates, drawing, user interactions and wake scheduling.

Data sources expose a headless snapshot with values, diagnostics and asset keys. The app watches definition and catalog revisions, then updates textures and registers changed contribution descriptions. Runtime enable switches and cooldowns are passed as a scoped contribution snapshot. A catalog persistence failure is retried at a bounded deadline.

Request completions are queued before the host is woken. The receiver checks both the request ID and generation to reject stale completions, including after deletion and reimport. Settings searches also wake the host when results arrive.
