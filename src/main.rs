mod config;
mod format;
mod network;
mod sample;

use std::io::Write;

fn main() {
    let config = config::path()
        .and_then(|path| config::read(&path))
        .unwrap_or_else(|error| {
            eprintln!("sysline: configuration: {error}; using CPU/MEM defaults");
            None
        })
        .unwrap_or_default();
    let samples = sample::sample(&config);
    let line = format::format_configured(&config, &samples);
    // The exit code is always 0, so report a failed write instead of panicking.
    if let Err(err) = writeln!(std::io::stdout(), "{line}") {
        eprintln!("sysline: failed to write to stdout: {err}");
    }
}
