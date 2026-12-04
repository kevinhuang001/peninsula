use super::*;

pub(super) fn opencli_version_supported(version: &str) -> bool {
    version
        .split(|character: char| !character.is_ascii_digit() && character != '.')
        .find(|part| part.chars().any(|character| character.is_ascii_digit()))
        .and_then(|part| part.trim_start_matches('.').split('.').next())
        .and_then(|major| major.parse::<u32>().ok())
        .is_some_and(|major| major >= 2)
}

pub(super) fn ensure_opencli_plugin(
    program: &Path,
    storage: &peninsula_sdk::storage::StorageArea,
    cancellation: &peninsula_sdk::execution::tasks::CancellationToken,
) -> Result<(), String> {
    let version_output = ProcessExecutor
        .run_with(
            ProcessSpec::new(program)
                .arg("--version")
                .timeout(Duration::from_secs(20)),
            cancellation,
            |_, _| {},
        )
        .map_err(|error| format!("OpenCLI process failed: {error}"))?;
    if !version_output.success() {
        return Err(format!(
            "OpenCLI version query failed ({}): {}",
            version_output.status.code().unwrap_or(-1),
            version_output.stderr_text().trim()
        ));
    }
    let version = version_output.stdout_text();
    let version = version.trim();
    if !opencli_version_supported(version) {
        return Err(format!("OpenCLI >=2.0.0 is required, found {version}"));
    }

    if poller::is_installed(program, cancellation)? {
        let update = ProcessExecutor
            .run_with(
                ProcessSpec::new(program)
                    .args(["plugin", "update", PLUGIN_NAME])
                    .timeout(Duration::from_secs(120)),
                cancellation,
                |_, _| {},
            )
            .map_err(|error| format!("OpenCLI process failed: {error}"))?;
        if !update.success() {
            return Err(format!(
                "unable to update OpenCLI plugin {PLUGIN_NAME} ({}): {}",
                update.status.code().unwrap_or(-1),
                update.stderr_text().trim()
            ));
        }
    } else {
        let install = ProcessExecutor
            .run_with(
                ProcessSpec::new(program)
                    .args(["plugin", "install", PLUGIN_SPEC])
                    .timeout(Duration::from_secs(120)),
                cancellation,
                |_, _| {},
            )
            .map_err(|error| format!("OpenCLI process failed: {error}"))?;
        if !install.success() {
            return Err(format!(
                "unable to install OpenCLI plugin {PLUGIN_NAME} ({}): {}",
                install.status.code().unwrap_or(-1),
                install.stderr_text().trim()
            ));
        }
        storage
            .write_bytes("managed-unread-plugin", b"Peninsula-managed\n")
            .map_err(|error| error.to_string())?;
    }
    if !poller::is_installed(program, cancellation)? {
        return Err(format!("OpenCLI did not register {PLUGIN_NAME}"));
    }
    Ok(())
}
