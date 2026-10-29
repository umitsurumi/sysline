use crate::config::Config;
use crate::sample::Samples;

pub fn format_configured(config: &Config, samples: &Samples) -> String {
    let mut segments = Vec::new();
    if config.display.cpu {
        segments.push(format!("CPU {:>3}%", field(samples.cpu)));
    }
    if config.display.memory {
        segments.push(format!("MEM {:>3}%", field(samples.memory)));
    }
    if config.display.swap {
        segments.push(format!("SWP {}", swap_field(samples.swap)));
    }
    if config.display.network {
        segments.push(format!(
            "DOWN {} UP {}",
            network_field(samples.network.map(|rate| rate.download)),
            network_field(samples.network.map(|rate| rate.upload))
        ));
    }
    segments.join(" ")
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
    match value.filter(|v| !v.is_nan()) {
        Some(v) => (v.clamp(0.0, 100.0).round() as u8).to_string(),
        None => "--".to_string(),
    }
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
