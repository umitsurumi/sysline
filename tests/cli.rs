use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use std::{fs, path::PathBuf};

struct ConfigDir(PathBuf);
static NEXT_CONFIG_DIR: AtomicU64 = AtomicU64::new(0);

impl ConfigDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "sysline-test-{}-{}-{}",
            std::process::id(),
            NEXT_CONFIG_DIR.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sysline"));
        command.env("XDG_CONFIG_HOME", &self.0);
        command.env("LC_ALL", "en_US.UTF-8");
        command
    }

    fn write(&self, text: &str) {
        fs::create_dir_all(self.0.join("sysline")).unwrap();
        fs::write(self.0.join("sysline/config.toml"), text).unwrap();
    }
}

impl Drop for ConfigDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_swap_only(output: &Output) {
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    assert!(stdout.starts_with("SWP "), "{output:?}");
    assert_eq!(stdout.len(), 11, "{output:?}");
    assert_eq!(output.status.code(), Some(0));
    if stdout == "SWP    --G\n" {
        assert!(stderr.contains("SWP: "), "{output:?}");
    } else {
        let value = stdout
            .strip_prefix("SWP ")
            .unwrap()
            .strip_suffix("G\n")
            .unwrap()
            .trim();
        assert!(
            value == "++++" || value.parse::<f64>().is_ok_and(|number| number >= 0.0),
            "{output:?}"
        );
        assert!(stderr.is_empty(), "{output:?}");
    }
}

#[test]
fn configure_refuses_non_interactive_input_without_writing_configuration() {
    for (locale, expected) in [
        ("en_US.UTF-8", "interactive terminal"),
        ("zh_CN.UTF-8", "交互终端"),
    ] {
        let directory = ConfigDir::new();
        let started = Instant::now();
        let output = directory
            .command()
            .env("LC_ALL", locale)
            .arg("configure")
            .output()
            .unwrap();
        assert!(!output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(String::from_utf8(output.stderr).unwrap().contains(expected));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!directory.0.join("sysline").exists());
    }
}

#[test]
fn help_version_and_unknown_arguments_never_run_the_status_sampler() {
    let expected_version = format!("sysline {}\n", env!("CARGO_PKG_VERSION"));
    for (locale, expected) in [("en_US.UTF-8", "Usage"), ("zh_CN.UTF-8", "用法")] {
        let directory = ConfigDir::new();
        for flag in ["--help", "-h"] {
            let started = Instant::now();
            let help = directory
                .command()
                .env("LC_ALL", locale)
                .arg(flag)
                .output()
                .unwrap();
            assert!(help.status.success());
            let stdout = String::from_utf8(help.stdout).unwrap();
            assert!(stdout.contains(expected), "{stdout:?}");
            assert!(stdout.contains("--version"), "{stdout:?}");
            assert!(help.stderr.is_empty());
            assert!(started.elapsed() < Duration::from_secs(1));
        }
        for flag in ["--version", "-V"] {
            let started = Instant::now();
            let version = directory
                .command()
                .env("LC_ALL", locale)
                .arg(flag)
                .output()
                .unwrap();
            assert!(version.status.success());
            assert_eq!(String::from_utf8(version.stdout).unwrap(), expected_version);
            assert!(version.stderr.is_empty());
            assert!(started.elapsed() < Duration::from_secs(1));
        }
        for arguments in [
            vec!["unknown"],
            vec!["configure", "unexpected"],
            vec!["--version", "extra"],
        ] {
            let output = directory
                .command()
                .env("LC_ALL", locale)
                .args(arguments)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(2));
            assert!(output.stdout.is_empty());
            assert!(String::from_utf8(output.stderr).unwrap().contains(expected));
        }
        assert!(!directory.0.join("sysline").exists());
    }
}

#[test]
fn cli_uses_message_locale_priority_and_english_fallback() {
    let directory = ConfigDir::new();
    for (all, messages, lang, expected) in [
        ("C", "zh_CN.UTF-8", "zh_CN.UTF-8", "Usage"),
        ("", "zh_CN.UTF-8", "en_US.UTF-8", "用法"),
        ("", "", "zh_TW.UTF-8", "用法"),
        ("fr_FR.UTF-8", "zh_CN.UTF-8", "zh_CN.UTF-8", "Usage"),
        ("", "", "", "Usage"),
    ] {
        let output = directory
            .command()
            .env("LC_ALL", all)
            .env("LC_MESSAGES", messages)
            .env("LANG", lang)
            .arg("--help")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(String::from_utf8(output.stdout).unwrap().contains(expected));
        assert!(output.stderr.is_empty());
    }
    assert!(!directory.0.join("sysline").exists());
}

#[test]
fn prints_one_status_line_and_exits_zero_within_two_seconds() {
    let started = Instant::now();
    let config = ConfigDir::new();
    let output = config.command().output().expect("failed to run sysline");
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
    assert!(!config.0.join("sysline").exists());
}

#[test]
fn configured_swap_can_be_the_only_metric_without_touching_user_configuration() {
    let config = ConfigDir::new();
    config.write("[display]\ncpu = false\nmemory = false\nswap = true\n");
    let output = config.command().output().unwrap();
    assert_swap_only(&output);
}

#[test]
fn empty_or_unset_xdg_config_home_uses_home_dot_config() {
    let config = ConfigDir::new();
    let home_config = config.0.join(".config/sysline");
    fs::create_dir_all(&home_config).unwrap();
    fs::write(
        home_config.join("config.toml"),
        "[display]\ncpu = false\nmemory = false\nswap = true\n",
    )
    .unwrap();

    for empty in [false, true] {
        let mut command = config.command();
        command.env("HOME", &config.0);
        if empty {
            command.env("XDG_CONFIG_HOME", "");
        } else {
            command.env_remove("XDG_CONFIG_HOME");
        }
        let output = command.output().unwrap();
        assert_swap_only(&output);
    }
}

#[test]
fn xdg_configuration_takes_precedence_over_home() {
    let config = ConfigDir::new();
    config.write("[display]\ncpu = false\nmemory = false\nswap = true\n");
    let home_config = config.0.join(".config/sysline");
    fs::create_dir_all(&home_config).unwrap();
    fs::write(
        home_config.join("config.toml"),
        "[display]\ncpu = false\nswap = false\n",
    )
    .unwrap();
    let output = config.command().env("HOME", &config.0).output().unwrap();
    assert_swap_only(&output);
}

#[test]
fn invalid_configuration_falls_back_without_changing_the_file() {
    let config = ConfigDir::new();
    for text in [
        "[display\n",
        "[display]\ncpu = false\nmemory = false\nswap = false\n",
        "[style.cpu]\nyellow = 90\nred = 70\n",
    ] {
        config.write(text);
        let output = config.command().output().unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            is_status_line(stdout.strip_suffix('\n').unwrap()),
            "{stdout:?}"
        );
        assert_eq!(output.status.code(), Some(0));
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("configuration:")
        );
        assert_eq!(
            fs::read_to_string(config.0.join("sysline/config.toml")).unwrap(),
            text
        );
    }
}

#[test]
fn unreadable_configuration_falls_back_with_a_diagnostic() {
    let config = ConfigDir::new();
    fs::create_dir_all(config.0.join("sysline/config.toml")).unwrap();
    let output = config.command().output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        is_status_line(stdout.strip_suffix('\n').unwrap()),
        "{stdout:?}"
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("configuration:")
    );
}

#[test]
fn relative_xdg_config_home_is_reported_without_using_a_relative_file() {
    let output = ConfigDir::new()
        .command()
        .env("XDG_CONFIG_HOME", "relative-config")
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        is_status_line(stdout.strip_suffix('\n').unwrap()),
        "{stdout:?}"
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("absolute path")
    );
}

#[test]
fn cpu_and_network_share_one_sampling_window() {
    let config = ConfigDir::new();
    config.write("[display]\nnetwork = true\n");
    let started = Instant::now();
    let output = config.command().output().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let line = stdout.strip_suffix('\n').unwrap();
    assert!(is_status_line(&line[..17]), "{line:?}");
    assert_eq!(line.len(), 45, "{line:?}");
    assert!(line[17..].starts_with(" DOWN "));
    assert!(line[17..].contains(" UP "));
    assert!(!line.contains('\n'));
}

#[test]
fn a_missing_manual_interface_keeps_its_fields_and_other_metrics() {
    let config = ConfigDir::new();
    config.write("[display]\ncpu = false\nnetwork = true\n[network]\nmode = 'manual'\ninterface = 'sysline-interface-does-not-exist'\n");
    let output = config.command().output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("MEM "));
    assert!(
        stdout.ends_with("% DOWN     --B/s UP     --B/s\n"),
        "{stdout:?}"
    );
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("is unavailable")
    );

    config.write("[display]\ncpu = false\nmemory = false\nnetwork = true\n[network]\nmode = 'manual'\ninterface = 'sysline-interface-does-not-exist'\n");
    let output = config.command().output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "DOWN     --B/s UP     --B/s\n"
    );
}

#[test]
fn missing_manual_interface_name_is_a_configuration_error() {
    let config = ConfigDir::new();
    config.write("[display]\nnetwork = true\n[network]\nmode = 'manual'\n");
    let output = config.command().output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(is_status_line(stdout.strip_suffix('\n').unwrap()));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("manual network mode requires an interface name")
    );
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
