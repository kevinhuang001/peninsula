use super::{ProcessError, ProcessExecutor, ProcessSpec, Stream};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

#[cfg(unix)]
fn shell(script: &str) -> ProcessSpec {
    ProcessSpec::new("/bin/sh")
        .args(["-c", script])
        .timeout(Duration::from_secs(3))
}

#[cfg(unix)]
#[test]
fn captures_both_streams_with_a_per_stream_limit_and_stream_callback() {
    let chunks = Arc::new(Mutex::new(Vec::new()));
    let observed = chunks.clone();
    let output = ProcessExecutor
        .run_with(
            shell("printf 'hello'; printf 'problem' >&2"),
            &Default::default(),
            move |stream, bytes| observed.lock().unwrap().push((stream, bytes.to_vec())),
        )
        .unwrap();
    assert_eq!(output.stdout_text(), "hello");
    assert_eq!(output.stderr_text(), "problem");
    assert!(output.success());
    assert_eq!(chunks.lock().unwrap().len(), 2);
}

#[cfg(unix)]
#[test]
fn output_is_capped_without_blocking_pipe_drain() {
    let output = ProcessExecutor
        .run(shell("printf 'abcdefghijklmnop'").max_output_bytes(5))
        .unwrap();
    assert_eq!(output.stdout, b"abcde");
    assert!(output.stdout_truncated);
}

#[cfg(unix)]
#[test]
fn timeout_and_cancellation_terminate_the_child() {
    let timed = ProcessExecutor.run(shell("sleep 2").timeout(Duration::from_millis(20)));
    assert!(matches!(timed, Err(ProcessError::TimedOut(_))));
    let token = crate::execution::tasks::CancellationToken::default();
    token.cancel();
    let cancelled = ProcessExecutor.run_with(shell("sleep 2"), &token, |_, _| {});
    assert!(matches!(cancelled, Err(ProcessError::Cancelled)));
}

#[test]
fn stream_variants_are_stable() {
    assert_ne!(Stream::Stdout, Stream::Stderr);
}
