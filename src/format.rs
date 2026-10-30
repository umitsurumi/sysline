use crate::config::{Config, Threshold};
use crate::sample::Samples;

pub const CPU_ICON: &str = " \u{f4bc} ";
pub const MEMORY_ICON: &str = " \u{efc5} ";
pub const SWAP_ICON: &str = " \u{f0ec} ";
pub const DOWNLOAD_ICON: &str = " \u{f019} ";
pub const UPLOAD_ICON: &str = " \u{f093} ";

pub fn format_preview(config: &Config, samples: &Samples) -> String {
    format_configured(config, samples)
        .replace("#[push-default]#[fg=yellow]", "\x1b[33m")
        .replace("#[push-default]#[fg=red]", "\x1b[31m")
        .replace("#[default]#[pop-default]", "\x1b[39m")
}

pub fn format_configured(config: &Config, samples: &Samples) -> String {
    let mut segments = Vec::new();
    if config.display.cpu {
        segments.push(styled(
            format!(
                "{} {:>3}%",
                label(config.style.icons, "CPU", CPU_ICON),
                field(samples.cpu)
            ),
            config.style.colors,
            percent(samples.cpu).map(f64::from),
            &config.style.cpu,
        ));
    }
    if config.display.memory {
        segments.push(styled(
            format!(
                "{} {:>3}%",
                label(config.style.icons, "MEM", MEMORY_ICON),
                field(samples.memory)
            ),
            config.style.colors,
            percent(samples.memory).map(f64::from),
            &config.style.memory,
        ));
    }
    if config.display.swap {
        segments.push(styled(
            format!(
                "{} {}",
                label(config.style.icons, "SWP", SWAP_ICON),
                swap_field(samples.swap)
            ),
            config.style.colors,
            samples.swap.map(|bytes| bytes as f64 / 1_073_741_824.0),
            &config.style.swap,
        ));
    }
    if config.display.network {
        segments.push(format!(
            "{} {} {} {}",
            label(config.style.icons, "DOWN", DOWNLOAD_ICON),
            network_field(samples.network.map(|rate| rate.download)),
            label(config.style.icons, "UP", UPLOAD_ICON),
            network_field(samples.network.map(|rate| rate.upload))
        ));
    }
    segments.join(" ")
}

fn label(icons: bool, text: &'static str, icon: &'static str) -> &'static str {
    if icons { icon } else { text }
}

fn styled(segment: String, enabled: bool, value: Option<f64>, threshold: &Threshold) -> String {
    let color = if enabled {
        match value {
            Some(value) if value >= threshold.red => Some("red"),
            Some(value) if value >= threshold.yellow => Some("yellow"),
            _ => None,
        }
    } else {
        None
    };
    match color {
        Some(color) => format!("#[push-default]#[fg={color}]{segment}#[default]#[pop-default]"),
        None => segment,
    }
}

pub fn swap_field(bytes: Option<u64>) -> String {
    match bytes {
        Some(bytes) => {
            let gib = (bytes as f64 / 1_073_741_824.0 * 10.0).round() / 10.0;
            if gib > 999.9 {
                " ++++G".to_string()
            } else {
                format!("{gib:>5.1}G")
            }
        }
        None => "   --G".to_string(),
    }
}

pub fn network_field(bytes_per_second: Option<f64>) -> String {
    let Some(mut value) = bytes_per_second.filter(|value| value.is_finite() && *value >= 0.0)
    else {
        return "    --B/s".to_string();
    };
    let units = ['B', 'K', 'M', 'G'];
    let mut unit = 0;
    while unit < units.len() - 1 && (value * 10.0).round() / 10.0 >= 1024.0 {
        value /= 1024.0;
        unit += 1;
    }
    let value = (value * 10.0).round() / 10.0;
    let number = format!("{value:.1}");
    if number.len() > 6 {
        format!("  ++++{}/s", units[unit])
    } else {
        format!("{number:>6}{}/s", units[unit])
    }
}

fn field(value: Option<f32>) -> String {
    match percent(value) {
        Some(v) => (v.round() as u8).to_string(),
        None => "--".to_string(),
    }
}

fn percent(value: Option<f32>) -> Option<f32> {
    value
        .filter(|value| !value.is_nan())
        .map(|value| value.clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::swap_field;
    use crate::config::{Config, Display};
    use crate::sample::Samples;

    fn format_line(cpu: Option<f32>, mem: Option<f32>) -> String {
        super::format_configured(
            &Config::default(),
            &Samples {
                cpu,
                memory: mem,
                ..Samples::default()
            },
        )
    }

    #[test]
    fn cpu_thresholds_color_at_the_boundary_and_restore_the_callers_style() {
        let mut config = Config::default();
        config.display.memory = false;
        config.style.colors = true;
        for (cpu, expected) in [
            (69.9, "CPU  70%"),
            (
                70.0,
                "#[push-default]#[fg=yellow]CPU  70%#[default]#[pop-default]",
            ),
            (
                89.9,
                "#[push-default]#[fg=yellow]CPU  90%#[default]#[pop-default]",
            ),
            (
                90.0,
                "#[push-default]#[fg=red]CPU  90%#[default]#[pop-default]",
            ),
        ] {
            assert_eq!(
                super::format_configured(
                    &config,
                    &Samples {
                        cpu: Some(cpu),
                        ..Samples::default()
                    }
                ),
                expected
            );
        }
    }

    #[test]
    fn memory_and_swap_have_separate_limits_and_invalid_values_never_alert() {
        let mut config = Config::default();
        config.display.swap = true;
        config.display.network = true;
        config.style.colors = true;
        let line = super::format_configured(
            &config,
            &Samples {
                cpu: None,
                memory: Some(80.0),
                swap: Some(4_294_967_296),
                network: Some(crate::network::NetworkRate {
                    download: f64::MAX,
                    upload: 0.0,
                }),
            },
        );
        assert_eq!(
            line,
            "CPU  --% #[push-default]#[fg=yellow]MEM  80%#[default]#[pop-default] #[push-default]#[fg=red]SWP   4.0G#[default]#[pop-default] DOWN   ++++G/s UP    0.0B/s"
        );
        assert!(
            !super::format_configured(
                &config,
                &Samples {
                    cpu: Some(f32::NAN),
                    ..Samples::default()
                }
            )
            .contains("#[")
        );
        config.style.colors = false;
        assert!(
            !super::format_configured(
                &config,
                &Samples {
                    cpu: Some(100.0),
                    memory: Some(100.0),
                    swap: Some(u64::MAX),
                    ..Samples::default()
                }
            )
            .contains("#[")
        );
    }

    #[test]
    fn icon_labels_preserve_metric_order_and_have_one_space_on_each_side() {
        let mut config = Config::default();
        config.display.swap = true;
        config.display.network = true;
        config.style.icons = true;
        let line = super::format_configured(&config, &Samples::default());
        assert_eq!(
            line,
            " \u{f4bc}   --%  \u{efc5}   --%  \u{f0ec}     --G  \u{f019}      --B/s  \u{f093}      --B/s"
        );
    }

    #[test]
    fn memory_and_swap_alert_at_each_boundary_and_honor_custom_limits() {
        let mut config = Config::default();
        config.display.cpu = false;
        config.style.colors = true;
        for (memory, expected_color) in [
            (79.9, None),
            (80.0, Some("yellow")),
            (89.9, Some("yellow")),
            (90.0, Some("red")),
        ] {
            let line = super::format_configured(
                &config,
                &Samples {
                    memory: Some(memory),
                    ..Samples::default()
                },
            );
            assert_eq!(line.contains("fg=yellow"), expected_color == Some("yellow"));
            assert_eq!(line.contains("fg=red"), expected_color == Some("red"));
        }
        config.display.memory = false;
        config.display.swap = true;
        for (swap, expected_color) in [
            (1_073_741_823, None),
            (1_073_741_824, Some("yellow")),
            (4_294_967_295, Some("yellow")),
            (4_294_967_296, Some("red")),
        ] {
            let line = super::format_configured(
                &config,
                &Samples {
                    swap: Some(swap),
                    ..Samples::default()
                },
            );
            assert_eq!(line.contains("fg=yellow"), expected_color == Some("yellow"));
            assert_eq!(line.contains("fg=red"), expected_color == Some("red"));
        }
        config.style.swap = crate::config::Threshold {
            yellow: 2.0,
            red: 8.0,
        };
        let line = super::format_configured(
            &config,
            &Samples {
                swap: Some(4_294_967_296),
                ..Samples::default()
            },
        );
        assert!(line.contains("fg=yellow"));
        assert!(!line.contains("fg=red"));
    }

    fn visible_columns(line: &str) -> usize {
        let mut chars = line.chars().peekable();
        let mut columns = 0;
        while let Some(ch) = chars.next() {
            if ch == '#' && chars.peek() == Some(&'[') {
                for ch in chars.by_ref() {
                    if ch == ']' {
                        break;
                    }
                }
            } else {
                // Output contains ASCII plus the five one-cell Nerd Font glyphs.
                columns += 1;
            }
        }
        columns
    }

    #[test]
    fn visible_width_is_stable_across_icons_colors_values_and_units() {
        let mut config = Config::default();
        config.display.swap = true;
        config.display.network = true;
        let states = [
            Samples::default(),
            Samples {
                cpu: Some(0.0),
                memory: Some(80.0),
                swap: Some(0),
                network: Some(crate::network::NetworkRate {
                    download: 0.0,
                    upload: 1024.0,
                }),
            },
            Samples {
                cpu: Some(100.0),
                memory: Some(100.0),
                swap: Some(u64::MAX),
                network: Some(crate::network::NetworkRate {
                    download: f64::MAX,
                    upload: 1_073_741_824.0,
                }),
            },
        ];
        for icons in [false, true] {
            config.style.icons = icons;
            for colors in [false, true] {
                config.style.colors = colors;
                for samples in &states {
                    let line = super::format_configured(&config, samples);
                    assert_eq!(visible_columns(&line), 56, "{line:?}");
                    assert!(visible_columns(&line) + "  12:34 29-Oct-26".len() <= 80);
                }
            }
        }
    }

    #[test]
    fn configured_metrics_have_fixed_order_and_disabled_metrics_are_absent() {
        let config = Config {
            display: Display {
                cpu: false,
                memory: true,
                swap: true,
                network: false,
            },
            ..Config::default()
        };
        assert_eq!(
            super::format_configured(
                &config,
                &Samples {
                    cpu: Some(12.0),
                    memory: Some(43.0),
                    swap: Some(0),
                    ..Samples::default()
                }
            ),
            "MEM  43% SWP   0.0G"
        );
        assert_eq!(
            super::format_configured(
                &Config::default(),
                &Samples {
                    cpu: Some(12.0),
                    memory: Some(43.0),
                    ..Samples::default()
                }
            ),
            "CPU  12% MEM  43%"
        );
    }

    #[test]
    fn swap_is_used_gibibytes_with_one_decimal_and_a_fixed_width() {
        assert_eq!(swap_field(Some(0)), "  0.0G");
        assert_eq!(swap_field(Some(1_342_177_280)), "  1.3G");
    }

    #[test]
    fn missing_and_overflow_swap_preserve_the_capacity_width() {
        assert_eq!(swap_field(None), "   --G");
        assert_eq!(swap_field(Some(1_073_634_449_817)), "999.9G");
        assert_eq!(swap_field(Some(1_073_688_136_909)), " ++++G");
        assert_eq!(swap_field(Some(u64::MAX)), " ++++G");
    }

    #[test]
    fn shows_both_values_right_aligned_to_three_columns() {
        assert_eq!(format_line(Some(12.0), Some(43.0)), "CPU  12% MEM  43%");
    }

    #[test]
    fn rounds_to_nearest_whole_percent() {
        assert_eq!(format_line(Some(12.5), Some(99.6)), "CPU  13% MEM 100%");
    }

    #[test]
    fn clamps_out_of_range_values_to_bounds() {
        assert_eq!(format_line(Some(150.0), Some(-5.0)), "CPU 100% MEM   0%");
    }

    #[test]
    fn shows_dashes_for_a_missing_value_and_keeps_the_other() {
        assert_eq!(format_line(None, Some(43.0)), "CPU  --% MEM  43%");
        assert_eq!(format_line(Some(12.0), None), "CPU  12% MEM  --%");
    }

    #[test]
    fn shows_dashes_for_nan() {
        assert_eq!(format_line(Some(f32::NAN), Some(43.0)), "CPU  --% MEM  43%");
        assert_eq!(format_line(Some(12.0), Some(f32::NAN)), "CPU  12% MEM  --%");
    }

    #[test]
    fn keeps_width_for_one_and_three_digit_values() {
        assert_eq!(format_line(Some(0.0), Some(100.0)), "CPU   0% MEM 100%");
        assert_eq!(format_line(Some(7.0), Some(7.0)), "CPU   7% MEM   7%");
    }

    #[test]
    fn shows_dashes_for_both_when_both_are_invalid() {
        assert_eq!(format_line(None, None), "CPU  --% MEM  --%");
        assert_eq!(format_line(Some(f32::NAN), None), "CPU  --% MEM  --%");
    }

    #[test]
    fn network_rates_use_binary_byte_units_with_one_decimal() {
        assert_eq!(super::network_field(Some(0.0)), "   0.0B/s");
        assert_eq!(super::network_field(Some(1023.0)), "1023.0B/s");
        assert_eq!(super::network_field(Some(1024.0)), "   1.0K/s");
        assert_eq!(super::network_field(Some(1_310_720.0)), "   1.3M/s");
        assert_eq!(super::network_field(Some(1_073_741_824.0)), "   1.0G/s");
        assert_eq!(super::network_field(Some(1023.96)), "   1.0K/s");
    }

    #[test]
    fn invalid_and_excessive_rates_keep_the_same_width() {
        for rate in [None, Some(f64::NAN), Some(f64::INFINITY), Some(-1.0)] {
            assert_eq!(super::network_field(rate), "    --B/s");
        }
        assert_eq!(super::network_field(Some(f64::MAX)), "  ++++G/s");
    }

    #[test]
    fn enabled_network_fields_remain_in_order_and_keep_the_total_width() {
        let config = Config {
            display: Display {
                cpu: true,
                memory: true,
                swap: true,
                network: true,
            },
            ..Config::default()
        };
        let samples = Samples {
            cpu: Some(12.0),
            memory: Some(43.0),
            swap: Some(0),
            network: Some(crate::network::NetworkRate {
                download: 1_048_576.0,
                upload: 2048.0,
            }),
        };
        let line = super::format_configured(&config, &samples);
        assert_eq!(
            line,
            "CPU  12% MEM  43% SWP   0.0G DOWN    1.0M/s UP    2.0K/s"
        );
        let missing = super::format_configured(&config, &Samples::default());
        let large = super::format_configured(
            &config,
            &Samples {
                cpu: Some(100.0),
                memory: Some(100.0),
                swap: Some(u64::MAX),
                network: Some(crate::network::NetworkRate {
                    download: f64::MAX,
                    upload: 1023.0,
                }),
            },
        );
        assert_eq!(line.len(), missing.len());
        assert_eq!(line.len(), large.len());
        assert!(line.len() + "  12:34 29-Oct-26".len() <= 80);
    }
}
