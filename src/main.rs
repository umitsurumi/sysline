mod config;
mod format;
mod sample;

use std::io::Write;

use sysinfo::System;

fn main() {
    let config = config::path()
        .and_then(|path| config::read(&path))
        .unwrap_or_else(|error| {
            eprintln!("sysline: configuration: {error}; using CPU/MEM defaults");
            None
        })
        .unwrap_or_default();
    let mut sys = System::new();
    let cpu = if config.display.cpu {
        valid_or_report("CPU", sample::cpu_percent(&mut sys))
    } else {
        None
    };
    let mem = if config.display.memory {
        valid_or_report("MEM", sample::memory_percent(&mut sys))
    } else {
        None
    };
    let swap = if config.display.swap {
        valid_or_report("SWP", sample::swap_used(&mut sys))
    } else {
        None
    };

    let line = format::format_configured(&config, cpu, mem, swap);
    // The exit code is always 0, so report a failed write instead of panicking.
    if let Err(err) = writeln!(std::io::stdout(), "{line}") {
        eprintln!("sysline: failed to write to stdout: {err}");
    }
}

/// Turns a failed sample into `None`, writing the reason to stderr.
fn valid_or_report<T>(label: &str, sample: Result<T, String>) -> Option<T> {
    sample
        .map_err(|reason| eprintln!("sysline: {label}: {reason}"))
        .ok()
}
