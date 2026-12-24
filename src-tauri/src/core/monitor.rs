use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Snapshot of CPU (%) and memory (bytes) for a single PID.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessMetrics {
    pub cpu_usage: f32,
    pub memory_bytes: u64,
    pub is_alive: bool,
}

/// Lightweight wrapper around `sysinfo::System` for querying managed service PIDs.
pub struct ResourceMonitor {
    system: System,
}

impl Default for ResourceMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceMonitor {
    pub fn new() -> Self {
        Self {
            system: System::new(),
        }
    }

    /// Refreshes only the requested PIDs and returns their metrics.
    pub fn sample_pids(&mut self, pids: &[u32]) -> std::collections::HashMap<u32, ProcessMetrics> {
        let sys_pids: Vec<Pid> = pids.iter().map(|&p| Pid::from_u32(p)).collect();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&sys_pids),
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );

        let mut out = std::collections::HashMap::with_capacity(pids.len());
        for &raw_pid in pids {
            let pid = Pid::from_u32(raw_pid);
            if let Some(proc_) = self.system.process(pid) {
                out.insert(
                    raw_pid,
                    ProcessMetrics {
                        cpu_usage: proc_.cpu_usage(),
                        memory_bytes: proc_.memory(),
                        is_alive: true,
                    },
                );
            } else {
                out.insert(raw_pid, ProcessMetrics::default());
            }
        }
        out
    }
}
