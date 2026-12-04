use super::*;
#[test]
fn same_executable_is_aggregated_before_ranking_but_same_name_at_other_paths_is_separate() {
    let sample = |pid, path: &str, cpu| ApplicationSnapshot {
        name: "browser".into(),
        path: Some(path.into()),
        processes: vec![ProcessIdentity {
            pid: Pid::from_u32(pid),
            started_at: 1,
        }],
        cpu_percent: cpu,
        memory_bytes: 1024,
        ..Default::default()
    };
    let applications = aggregate_applications(vec![
        sample(1, "/apps/browser", 20.0),
        sample(2, "/apps/browser", 30.0),
        sample(3, "/other/browser", 40.0),
    ]);
    assert_eq!(applications.len(), 2);
    let ranked = ranked(applications, true);
    assert_eq!(ranked[0].cpu_percent, 50.0);
    assert_eq!(ranked[0].memory_bytes, 2048);
    assert_eq!(ranked[0].process_count(), 2);
    assert_eq!(ranked[1].process_count(), 1);
}
#[test]
fn macos_bundle_helpers_are_one_application() {
    let samples = [
        "/Applications/Browser.app/Contents/MacOS/Browser",
        "/Applications/Browser.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper",
    ]
    .into_iter()
    .enumerate()
    .map(|(pid, path)| ApplicationSnapshot {
        name: path.into(),
        path: Some(path.into()),
        processes: vec![ProcessIdentity {
            pid: Pid::from_u32(pid as u32 + 2),
            started_at: 1,
        }],
        ..Default::default()
    })
    .collect();
    let applications = aggregate_applications(samples);
    assert_eq!(applications.len(), 1);
    assert_eq!(applications[0].process_count(), 2);
    assert_eq!(applications[0].name, "Browser");
    assert_eq!(
        applications[0].path.as_deref(),
        Some(Path::new("/Applications/Browser.app"))
    );
}
#[cfg(target_os = "macos")]
#[test]
fn macos_nested_helper_uses_the_system_icon_for_its_outer_bundle() {
    let bundle = Path::new("/System/Library/CoreServices/Finder.app");
    let helper = bundle.join("Contents/Helpers/Helper.app/Contents/MacOS/Helper");
    let mut cache = IconCache::default();
    let icon = cache.get(application_path(&helper)).unwrap();
    assert_eq!(icon.size, [32, 32]);
    assert!(icon.rgba.chunks_exact(4).any(|pixel| pixel[3] == 255));
    assert_eq!(cache.get(bundle), Some(icon));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn terminating_a_group_skips_a_process_whose_start_time_changed() {
    use std::process::{Child, Command};
    use std::time::Duration;

    struct TestProcess(Child);
    impl Drop for TestProcess {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let spawn = || {
        let mut command = Command::new("/bin/sleep");
        command.arg("30");
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::process::CommandExt;

            // exec preserves ignored signals set in the child.
            unsafe {
                command.pre_exec(|| {
                    if libc::signal(libc::SIGTERM, libc::SIG_IGN) == libc::SIG_ERR {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        TestProcess(command.spawn().unwrap())
    };
    let mut original = spawn();
    let mut stale = spawn();
    let original_pid = Pid::from_u32(original.0.id());
    let stale_pid = Pid::from_u32(stale.0.id());
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[original_pid, stale_pid]),
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    let process = system.process(original_pid).unwrap();
    let app = ApplicationSnapshot {
        path: process.exe().map(PathBuf::from),
        name: process.name().to_string_lossy().into_owned(),
        processes: vec![
            ProcessIdentity {
                pid: original_pid,
                started_at: process.start_time(),
            },
            ProcessIdentity {
                pid: stale_pid,
                started_at: system.process(stale_pid).unwrap().start_time() + 1,
            },
        ],
        ..Default::default()
    };
    assert!(app.terminate());
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(status) = original.0.try_wait().unwrap() {
            #[cfg(target_os = "macos")]
            {
                use std::os::unix::process::ExitStatusExt;

                assert_eq!(status.signal(), Some(libc::SIGKILL));
            }
            assert!(!status.success());
            break;
        }
        assert!(Instant::now() < deadline, "target process did not exit");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(stale.0.try_wait().unwrap().is_none());
}
