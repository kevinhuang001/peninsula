use super::Status;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(super) fn status() -> Result<Status, String> {
    read_status(&entry_path()?).map_err(|error| error.to_string())
}

pub(super) fn set_enabled(enabled: bool) -> Result<(), String> {
    let path = entry_path()?;
    if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        install(&path, &executable)
    } else {
        uninstall(&path).map_err(|error| error.to_string())
    }
}

fn entry_path() -> Result<PathBuf, String> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|home| home.join(".config")))
        .ok_or("找不到用户配置目录")?;
    Ok(config.join("autostart/dev.peninsula.islandlab.desktop"))
}

fn read_status(path: &Path) -> io::Result<Status> {
    match fs::read_to_string(path) {
        Ok(entry) => {
            let disabled = entry.lines().any(|line| {
                matches!(
                    line.trim(),
                    "Hidden=true" | "X-GNOME-Autostart-enabled=false"
                )
            });
            Ok(if disabled {
                Status::Disabled
            } else {
                Status::Enabled
            })
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Status::Disabled),
        Err(error) => Err(error),
    }
}

fn install(path: &Path, executable: &Path) -> Result<(), String> {
    let command = exec_value(executable)?;
    let directory = path.parent().ok_or("找不到自启目录")?;
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let mut entry =
        tempfile::NamedTempFile::new_in(directory).map_err(|error| error.to_string())?;
    writeln!(
        entry,
        "[Desktop Entry]\nType=Application\nName=Peninsula\nExec={command}"
    )
    .map_err(|error| error.to_string())?;
    entry
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    entry
        .persist(path)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}

fn uninstall(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn exec_value(path: &Path) -> Result<String, String> {
    let path = path.to_str().ok_or("桌面自启要求使用 UTF-8 路径")?;
    // Some desktop launchers validate the executable before expanding %%.
    if path.contains(['=', '%']) || path.chars().any(char::is_control) {
        return Err("应用路径包含桌面自启不支持的字符".into());
    }
    // Desktop Entry string escaping applies before Exec argument quoting.
    let mut command = String::from("\"");
    for character in path.chars() {
        match character {
            '\\' => command.push_str("\\\\\\\\"),
            '"' | '$' | '\x60' => {
                command.push_str("\\\\");
                command.push(character);
            }
            _ => command.push(character),
        }
    }
    command.push('"');
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_registration_is_reversible_and_quotes_the_executable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("autostart/peninsula.desktop");
        let executable = Path::new("/opt/Peninsula $HOME/setup files/island-lab");
        assert_eq!(read_status(&path).unwrap(), Status::Disabled);
        install(&path, executable).unwrap();
        assert_eq!(read_status(&path).unwrap(), Status::Enabled);
        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains(r#"Exec="/opt/Peninsula \\$HOME/setup files/island-lab""#));
        assert!(install(&path, Path::new("/opt/100% ready/island-lab")).is_err());
        uninstall(&path).unwrap();
        uninstall(&path).unwrap();
        assert_eq!(read_status(&path).unwrap(), Status::Disabled);
    }
}
