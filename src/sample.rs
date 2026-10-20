use sysinfo::System;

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
