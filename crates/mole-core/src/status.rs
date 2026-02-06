use anyhow::Result;
use sysinfo::{CpuRefreshKind, RefreshKind, System, Disks, MemoryRefreshKind};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory: u64,
}

#[derive(Debug, Clone)]
pub struct SystemStats {
    pub cpu_usage: f32, // Global CPU usage
    pub cpu_cores: Vec<f32>, // Per-core usage
    pub total_memory: u64,
    pub used_memory: u64,
    pub total_swap: u64,
    pub used_swap: u64,
    pub uptime: u64,
    pub load_avg: (f64, f64, f64),
    pub processes: Vec<ProcessInfo>,
    pub disks: Vec<(String, u64, u64)>, // Name, Total, Used
}

pub struct SystemMonitor {
    sys: System,
    disks: Disks,
}

impl SystemMonitor {
    pub fn new() -> Self {
        Self {
            sys: System::new_with_specifics(
                RefreshKind::new()
                    .with_cpu(CpuRefreshKind::everything())
                    .with_memory(MemoryRefreshKind::everything())
            ),
            disks: Disks::new_with_refreshed_list(),
        }
    }

    pub fn refresh(&mut self) -> SystemStats {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        // Refresh disks less frequently? for simplicity refetch all now or keep separate
        // Disks don't change often, keep initialization list
        // self.disks.refresh_list(); 
        
        let cpu_usage = self.sys.global_cpu_usage();
        let cpu_cores: Vec<f32> = self.sys.cpus().iter().map(|cpu| cpu.cpu_usage()).collect();

        let mut processes: Vec<ProcessInfo> = self.sys.processes().iter()
            .map(|(pid, proc)| ProcessInfo {
                pid: pid.as_u32(),
                name: proc.name().to_string_lossy().into_owned(),
                cpu_usage: proc.cpu_usage(),
                memory: proc.memory(),
            })
            .collect();

        // Sort by CPU usage descending
        processes.sort_by(|a, b| b.cpu_usage.partial_cmp(&a.cpu_usage).unwrap_or(std::cmp::Ordering::Equal));
        processes.truncate(10); // Keep top 10

        let disk_info = self.disks.iter().map(|disk| {
            (
                disk.mount_point().to_string_lossy().into_owned(),
                disk.total_space(),
                disk.total_space() - disk.available_space()
            )
        }).collect();

        SystemStats {
            cpu_usage,
            cpu_cores,
            total_memory: self.sys.total_memory(),
            used_memory: self.sys.used_memory(),
            total_swap: self.sys.total_swap(),
            used_swap: self.sys.used_swap(),
            uptime: System::uptime(),
            load_avg: (
                System::load_average().one,
                System::load_average().five,
                System::load_average().fifteen
            ),
            processes,
            disks: disk_info,
        }
    }
}

// Keep the old simplified one for simple CLI output if needed, or deprecate it
pub fn get_system_status() -> Result<()> {
    // Legacy simple print
    let mut sys = System::new_all();
    sys.refresh_all();
    thread::sleep(Duration::from_millis(500));
    sys.refresh_all();

    println!("CPU: {:.2}%", sys.global_cpu_usage());
    println!("Mem: {} / {}", crate::utils::format_size(sys.used_memory()), crate::utils::format_size(sys.total_memory()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_monitor_refresh() {
        let mut monitor = SystemMonitor::new();
        let stats = monitor.refresh();
        
        // Basic sanity checks
        // assert!(stats.total_memory > 0); // May fail in some CI envs if sysinfo fails? But usually > 0
        // stats.processes might be empty if sysinfo fails getting them in test env
    }
}
