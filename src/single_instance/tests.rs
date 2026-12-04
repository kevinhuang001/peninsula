use super::*;

#[test]
fn instance_is_exclusive_and_can_restart_after_guard_drop() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("app/instance.lock");
    let first = InstanceGuard::acquire_at(&path).unwrap().unwrap();
    assert!(InstanceGuard::acquire_at(&path).unwrap().is_none());
    drop(first);
    assert!(InstanceGuard::acquire_at(&path).unwrap().is_some());
}

#[test]
fn lock_child_probe() {
    let Some(path) = env::var_os("PENINSULA_TEST_INSTANCE_LOCK") else {
        return;
    };
    let guard = InstanceGuard::acquire_at(Path::new(&path)).unwrap();
    // process::exit intentionally skips Rust destructors. The OS must still
    // release the lock, including after an unexpected application exit.
    std::process::exit(if guard.is_some() { 0 } else { 23 });
}

#[test]
fn separate_processes_cannot_overlap_and_exit_does_not_leave_a_stale_lock() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("instance.lock");
    let first = InstanceGuard::acquire_at(&path).unwrap().unwrap();
    let probe = || {
        crate::core::external::process::command(env::current_exe().unwrap())
            .args(["--exact", "single_instance::tests::lock_child_probe"])
            .env("PENINSULA_TEST_INSTANCE_LOCK", &path)
            .output()
            .unwrap()
            .status
            .code()
    };
    assert_eq!(probe(), Some(23));
    drop(first);
    assert_eq!(probe(), Some(0));
    assert_eq!(probe(), Some(0));
}

#[test]
fn lock_io_errors_are_not_mistaken_for_another_running_instance() {
    let root = tempfile::tempdir().unwrap();
    assert!(InstanceGuard::acquire_at(root.path()).is_err());
}
