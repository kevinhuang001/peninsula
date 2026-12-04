use super::*;
#[test]
fn discovers_relative_and_absolute_firefox_profiles() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(
        folder.path().join("profiles.ini"),
        "[Profile0]\nIsRelative=1\nPath=Profiles/a\n[Profile1]\nIsRelative=0\nPath=/custom/b\n",
    )
    .unwrap();
    let paths = profile_ini_paths(folder.path());
    assert_eq!(paths[0], folder.path().join("Profiles/a"));
    assert_eq!(paths[1], PathBuf::from("/custom/b"));
}
