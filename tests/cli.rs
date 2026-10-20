use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn prints_one_status_line_and_exits_zero_within_two_seconds() {
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_sysline"))
        .output()
        .expect("failed to run sysline");
    let elapsed = started.elapsed();

    assert_eq!(output.status.code(), Some(0));
    assert!(elapsed < Duration::from_secs(2), "took {elapsed:?}");

    let stdout = String::from_utf8(output.stdout).expect("stdout is not UTF-8");
    let line = stdout
        .strip_suffix('\n')
        .expect("stdout does not end with a newline");
    assert!(
        !line.contains('\n'),
        "stdout has more than one line: {stdout:?}"
    );
    assert!(is_status_line(line), "unexpected status line: {line:?}");
}

/// `CPU {:>3}% MEM {:>3}%`, where each value is a whole percentage or `--`.
fn is_status_line(line: &str) -> bool {
    line.is_ascii()
        && line.len() == 17
        && line.starts_with("CPU ")
        && is_value(&line[4..7])
        && &line[7..13] == "% MEM "
        && is_value(&line[13..16])
        && line.ends_with('%')
}

/// A three-column, right-aligned field holding 0–100 or `--`.
fn is_value(field: &str) -> bool {
    let value = field.trim_start();
    let valid = value == "--"
        || value
            .parse::<u8>()
            .is_ok_and(|n| n <= 100 && n.to_string() == value);
    valid && format!("{value:>3}") == field
}
