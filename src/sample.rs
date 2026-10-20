use std::thread;
use std::time::Duration;

use sysinfo::System;

/// Gap between the two CPU refreshes. `sysinfo` needs at least 200ms; a full
/// second smooths the reading so a momentary spike doesn't dominate it.
const CPU_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

/// Overall CPU usage across all cores, as a percentage.
pub fn cpu_percent(sys: &mut System) -> Result<f32, String> {
    sys.refresh_cpu_usage();
    thread::sleep(CPU_SAMPLE_INTERVAL);
    sys.refresh_cpu_usage();
    // sysinfo leaves the CPU list empty (and reports 0%) when it can't read CPU data.
    if sys.cpus().is_empty() {
        return Err("no CPU data available".to_string());
    }
    let usage = sys.global_cpu_usage();
    if usage.is_nan() {
        return Err("global CPU usage is NaN".to_string());
    }
    Ok(usage)
}

/// Memory in use as a percentage of physical memory, using `sysinfo`'s
/// definition of "used" (which matches Activity Monitor on macOS and
/// `MemTotal - MemAvailable` on Linux).
pub fn memory_percent(sys: &mut System) -> Result<f32, String> {
    sys.refresh_memory();
    let total = sys.total_memory();
    if total == 0 {
        return Err("total memory reported as 0".to_string());
    }
    Ok((sys.used_memory() as f64 / total as f64 * 100.0) as f32)
}
