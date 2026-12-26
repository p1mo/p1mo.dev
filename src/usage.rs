use std::{
    io,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use sysinfo::{
    get_current_pid,
    ProcessRefreshKind,
    ProcessesToUpdate,
    System,
};

use crate::Error;
use super::visitors::{Online, Visitors};



#[derive(Debug, Clone, Copy, Default)]
pub struct Usage {
    pub uptime: u64,          // Process uptime (seconds)

    pub cpu_usage: f32,       // Process CPU usage (%)
    pub cpu_cores: usize,     // Available logical CPU cores

    pub ram_used: u64,        // Process RAM (bytes)
    pub ram_virtual: u64,     // Process virtual memory (bytes)
    pub ram_total: u64,       // Total system RAM (bytes)
}


impl Usage {

    /// Automatically formats bytes as B, KiB, MiB, GiB, TiB, PiB or EiB.
    pub fn format_bytes(bytes: u64) -> String {
        const UNITS: [&str; 7] = [
            "B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB",
        ];

        let mut size = bytes as f64;
        let mut unit = 0;

        while size >= 1024.0 && unit < UNITS.len() - 1 {
            size /= 1024.0;
            unit += 1;
        }

        if unit == 0 {
            format!("{} {}", bytes, UNITS[unit])
        } else {
            format!("{:.2} {}", size, UNITS[unit])
        }
    }

    /// Formats uptime as days, hours, minutes and seconds.
    pub fn uptime_display(&self) -> String {
        let days = self.uptime / 86_400;
        let hours = (self.uptime % 86_400) / 3_600;
        let minutes = (self.uptime % 3_600) / 60;
        let seconds = self.uptime % 60;

        if days > 0 {
            format!("{days}d {hours:02}h {minutes:02}m {seconds:02}s")
        } else if hours > 0 {
            format!("{hours}h {minutes:02}m {seconds:02}s")
        } else if minutes > 0 {
            format!("{minutes}m {seconds:02}s")
        } else {
            format!("{seconds}s")
        }
    }

    pub fn ram_used_display(&self) -> String {
        Self::format_bytes(self.ram_used)
    }

    #[allow(unused)]
    pub fn ram_virtual_display(&self) -> String {
        Self::format_bytes(self.ram_virtual)
    }

    pub fn ram_total_display(&self) -> String {
        Self::format_bytes(self.ram_total)
    }

    /// Process RAM relative to total system RAM.
    pub fn ram_usage(&self) -> f32 {
        if self.ram_total == 0 {
            return 0.0;
        }

        (self.ram_used as f64 / self.ram_total as f64 * 100.0) as f32
    }

    /// Process CPU usage normalized to available logical cores.
    pub fn cpu_usage_normalized(&self) -> f32 {
        self.cpu_usage / self.cpu_cores.max(1) as f32
    }
}


/// Collects a snapshot for the current process.
fn collect_usage(
    sys: &System,
    pid: sysinfo::Pid,
    cpu_cores: usize,
) -> Option<Usage> {
    let process = sys.process(pid)?;

    Some(Usage {
        uptime: process.run_time(),

        cpu_usage: process.cpu_usage(),
        cpu_cores,

        ram_used: process.memory(),
        ram_virtual: process.virtual_memory(),
        ram_total: sys.total_memory(),
    })
}


#[derive(Debug, Clone, Default)]
pub struct Monitor {
    usage: Arc<RwLock<Usage>>,
    started: Arc<AtomicBool>,
    pub visitors: Visitors,
}


impl Monitor {

    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the background monitoring thread.
    pub fn run(&self) -> Result<(), Error> {
        // Prevent multiple monitoring threads.
        if self.started.compare_exchange(
            false,
            true,
            Ordering::AcqRel,
            Ordering::Acquire,
        ).is_err() {
            return Ok(());
        }

        // Get current process ID.
        let pid = match get_current_pid() {
            Ok(pid) => pid,
            Err(err) => {
                self.started.store(false, Ordering::Release);

                return Err(Error::Io(io::Error::new(
                    io::ErrorKind::Other,
                    err.to_string(),
                )));
            }
        };

        // Initialize sysinfo.
        let sys = match System::new() {
            Ok(sys) => sys,
            Err(err) => {
                self.started.store(false, Ordering::Release);

                return Err(Error::Io(io::Error::new(
                    io::ErrorKind::Other,
                    err.to_string(),
                )));
            }
        };

        let usage = Arc::clone(&self.usage);

        let interval = Duration::from_secs(1)
            .max(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);

        let cpu_cores = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);

        let result = thread::Builder::new()
            .name("p1mo-monitor".into())
            .spawn(move || {
                let mut sys = sys;

                let pids = [pid];

                let refresh = ProcessRefreshKind::nothing()
                    .with_cpu()
                    .with_memory()
                    .without_tasks();

                // Initial memory refresh.
                sys.refresh_memory();

                // Initial process refresh (CPU baseline).
                sys.refresh_processes_specifics(
                    ProcessesToUpdate::Some(&pids),
                    true,
                    refresh,
                );

                // Publish initial statistics.
                if let Some(snapshot) = collect_usage(&sys, pid, cpu_cores) {
                    *usage.write().unwrap_or_else(|e| e.into_inner()) =
                        snapshot;
                }

                loop {
                    thread::sleep(interval);

                    // Refresh system memory.
                    sys.refresh_memory();

                    // Refresh only our own process.
                    sys.refresh_processes_specifics(
                        ProcessesToUpdate::Some(&pids),
                        true,
                        refresh,
                    );

                    if let Some(snapshot) = collect_usage(&sys, pid, cpu_cores) {
                        *usage.write().unwrap_or_else(|e| e.into_inner()) =
                            snapshot;
                    }
                }
            });

        if let Err(err) = result {
            self.started.store(false, Ordering::Release);
            return Err(Error::Io(err));
        }

        Ok(())
    }

    /// Returns the latest usage snapshot.
    pub fn get(&self) -> Usage {
        *self.usage.read().unwrap_or_else(|e| e.into_inner())
    }


    /// Guests and bots on the site right now.
    pub fn online(&self) -> Online {
        self.visitors.online()
    }

    /// Returns formatted system usage.
    pub fn uptime_display(&self) -> String {
        self.get().uptime_display()
    }

    /// Returns formatted system usage.
    pub fn cpu_as_string(&self) -> String {
        let usage = self.get();
        format!("{:.2}%", usage.cpu_usage_normalized())
    }

    /// Returns formatted system usage.
    pub fn cores_as_string(&self) -> String {
        let usage = self.get();
        format!("{}", usage.cpu_cores)
    }

    /// Returns formatted system usage.
    pub fn ram_as_string(&self) -> String {
        let usage = self.get();
        format!("{} / {}", usage.ram_used_display(), usage.ram_total_display())
    }

    /// Returns formatted system usage.
    pub fn ram_percent_as_string(&self) -> String {
        let usage = self.get();
        format!("{:.2}%", usage.ram_usage())
    }

}