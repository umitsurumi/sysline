use std::thread;
use std::time::Duration;

use crate::{
    config::Config,
    network::{NetworkRate, NetworkSample},
};
use sysinfo::System;

/// Gap between the two CPU refreshes. `sysinfo` needs at least 200ms; a full
/// second smooths the reading so a momentary spike doesn't dominate it.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default)]
pub struct Samples {
    pub cpu: Option<f32>,
    pub memory: Option<f32>,
    pub swap: Option<u64>,
    pub network: Option<NetworkRate>,
}

pub fn sample(config: &Config) -> Samples {
    let mut system = System::new();
    if config.display.cpu {
        system.refresh_cpu_usage();
    }
    let network = if config.display.network {
        report("NET", NetworkSample::start(&config.network))
    } else {
        None
    };
    if config.display.cpu || network.is_some() {
        thread::sleep(SAMPLE_INTERVAL);
    }
    Samples {
        cpu: if config.display.cpu {
            report("CPU", cpu_percent(&mut system))
        } else {
            None
        },
        network: network.and_then(|sample| report("NET", sample.finish())),
        memory: if config.display.memory {
            report("MEM", memory_percent(&mut system))
        } else {
            None
        },
        swap: if config.display.swap {
            report("SWP", swap_used(&mut system))
        } else {
            None
        },
    }
}

fn report<T>(label: &str, sample: Result<T, String>) -> Option<T> {
    sample
        .map_err(|reason| eprintln!("sysline: {label}: {reason}"))
        .ok()
}

/// Overall CPU usage across all cores, as a percentage.
fn cpu_percent(sys: &mut System) -> Result<f32, String> {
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

/// Used swap in bytes; zero is valid even when no swap space is configured.
pub fn swap_used(sys: &mut System) -> Result<u64, String> {
    #[cfg(target_os = "macos")]
    sysctl_readable(c"vm.swapusage")?;
    sys.refresh_memory();
    if sys.total_memory() == 0 {
        return Err("memory data unavailable; cannot read swap".to_string());
    }
    Ok(sys.used_swap())
}

#[cfg(target_os = "macos")]
fn sysctl_readable(name: &std::ffi::CStr) -> Result<(), String> {
    let mut size = 0;
    // sysinfo maps a rejected swap query to zero; check access without using
    // native counters as metric data. Null newp makes this a read-only query.
    // SAFETY: name is NUL-terminated, size is writable, and no output buffer is passed.
    let result = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 {
        return Err(format!(
            "swap data unavailable: {}",
            std::io::Error::last_os_error()
        ));
    }
    if size == 0 {
        return Err("swap data unavailable: empty system response".to_string());
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn sysctl_access_is_available_for_system_data_and_reports_an_unavailable_query() {
        assert!(super::sysctl_readable(c"hw.memsize").is_ok());
        assert!(
            super::sysctl_readable(c"sysline.unavailable.swap")
                .unwrap_err()
                .contains("swap data unavailable")
        );
    }
}
