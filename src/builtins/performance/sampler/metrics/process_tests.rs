use super::*;
#[test]
fn process_rankings_are_independent_bounded_and_stable_for_ties() {
    let data: Vec<_> = (1..=24)
        .map(|pid| ApplicationSnapshot {
            name: format!("process-{pid}"),
            processes: vec![ProcessIdentity {
                pid: Pid::from_u32(pid),
                started_at: 1,
            }],
            cpu_percent: (pid / 2) as f32,
            memory_bytes: u64::from(25 - pid) * 1024,
            ..Default::default()
        })
        .collect();
    let cpu = ranked(data.clone(), true);
    let memory = ranked(data, false);
    assert_eq!(cpu.len(), 10);
    assert_eq!(memory.len(), 10);
    assert_eq!(cpu[0].processes[0].pid.as_u32(), 24);
    assert_eq!(memory[0].processes[0].pid.as_u32(), 1);
    assert!(cpu.windows(2).all(|p| p[0].cpu_percent >= p[1].cpu_percent));
    assert!(memory
        .windows(2)
        .all(|p| p[0].memory_bytes >= p[1].memory_bytes));
    assert_eq!(cpu[1].processes[0].pid.as_u32(), 22);
    assert_eq!(cpu[2].processes[0].pid.as_u32(), 23);
}
#[test]
fn first_sample_reads_memory_and_waits_for_cpu_baseline() {
    let mut sampler = MetricsSampler::default();
    let first = sampler.sample(true);
    assert!(!first.ready);
    assert!(first.top_cpu.iter().all(|p| p.cpu_percent == 0.0));
    assert!(first.memory_total > 0);
    assert!(first.memory_used <= first.memory_total);
    assert!(!first.top_memory.is_empty());
    #[cfg(target_os = "linux")]
    for p in first.top_memory.iter().chain(&first.top_cpu) {
        if let Ok(status) = std::fs::read_to_string(format!("/proc/{}/status", p.processes[0].pid))
        {
            let tgid = status
                .lines()
                .find_map(|line| line.strip_prefix("Tgid:"))
                .unwrap()
                .trim()
                .parse::<u32>()
                .unwrap();
            assert_eq!(
                p.processes[0].pid.as_u32(),
                tgid,
                "individual threads must not duplicate process RSS"
            );
        }
    }
}
