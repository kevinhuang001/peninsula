# Settings

The Core settings stores are authoritative for committed extension and contribution values. The extension runtime owns effective settings and applies live or reload policies. Restart-only settings remain committed until the next launch.

App preferences hold the user's appearance, navigation and contribution switches. Editors keep their draft text and validated form values in the UI. When an editor reports a change, the app submits it through the host's typed settings methods and refreshes its snapshot. After registry or contribution changes, revision checks refresh the applicable configuration without scanning or writing every frame. Save failures appear in the settings surface.

The data-source window and Notifications settings edit the same contribution records. Data-source definitions, parameter values and pending-alert state remain managed by the data-source runtime. Secrets are independent of ordinary preference records and retain the existing storage and encryption format.
