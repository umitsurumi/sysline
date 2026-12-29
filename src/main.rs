mod config;
mod format;
mod language;
mod network;
mod sample;
mod wizard;

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let language = language::Language::detect();
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [] => {
            show_status();
            ExitCode::SUCCESS
        }
        [argument] if argument == "configure" => match wizard::run(language) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("sysline: {error}");
                ExitCode::FAILURE
            }
        },
        [argument] if argument == "--version" || argument == "-V" => {
            println!("sysline {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        [argument] if argument == "--help" || argument == "-h" => {
            println!(
                "{}",
                language.text(
                    "Usage: sysline [configure]\nRun without arguments to show status; configure opens the setup wizard.\nOptions: -h, --help (show help), -V, --version (show version)",
                    "用法：sysline [configure]\n直接运行显示状态；configure 打开配置向导。\n选项：-h, --help（显示帮助），-V, --version（显示版本）",
                )
            );
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "{}",
                language.text(
                    "Usage: sysline [configure]. Use --help for details.",
                    "用法：sysline [configure]，使用 --help 查看说明。",
                )
            );
            ExitCode::from(2)
        }
    }
}

fn show_status() {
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
