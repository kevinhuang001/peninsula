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
