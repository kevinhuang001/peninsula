# Settings

Core's versioned stores own committed extension and contribution values. The extension host owns the effective configuration and applies live and reload policies. Values marked restart-only are written to disk and reported as pending until the next launch.

Application preferences hold appearance, navigation and contribution switches. Forms keep drafts for unfinished input. A form queues a setting change by its extension or contribution ID. The application saves the affected values and refreshes that owner's form from Core. Changes to available contributions refresh the catalog by registry revision.

Validation and write errors appear in the settings page. If a saved configuration fails during a runtime reload or contribution startup, the page reports that the saved change could not be applied. A failed application-preference write keeps its pending switches available for the next explicit edit.

The data-source window and Notifications settings edit the same contribution records. Source definitions, parameters and pending alerts use Core's data-source store. Secrets use their existing independent storage and encryption format.
