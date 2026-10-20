mod format;
mod sample;

use std::io::Write;

use sysinfo::System;

fn main() {
    let mut sys = System::new();
    let cpu = valid_or_report("CPU", sample::cpu_percent(&mut sys));
    let mem = valid_or_report("MEM", sample::memory_percent(&mut sys));

    let line = format::format_line(cpu, mem);
    // The exit code is always 0, so report a failed write instead of panicking.
    if let Err(err) = writeln!(std::io::stdout(), "{line}") {
        eprintln!("sysline: failed to write to stdout: {err}");
    }
}

/// Turns a failed sample into `None`, writing the reason to stderr.
fn valid_or_report(label: &str, sample: Result<f32, String>) -> Option<f32> {
    sample
        .map_err(|reason| eprintln!("sysline: {label}: {reason}"))
        .ok()
}
