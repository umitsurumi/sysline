use crate::config::Config;

pub fn format_configured(
    config: &Config,
    cpu: Option<f32>,
    mem: Option<f32>,
    swap: Option<u64>,
) -> String {
    let mut segments = Vec::new();
    if config.display.cpu {
        segments.push(format!("CPU {:>3}%", field(cpu)));
    }
    if config.display.memory {
        segments.push(format!("MEM {:>3}%", field(mem)));
    }
    if config.display.swap {
        segments.push(format!("SWP {}", swap_field(swap)));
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

    fn format_line(cpu: Option<f32>, mem: Option<f32>) -> String {
        super::format_configured(&Config::default(), cpu, mem, None)
    }

    #[test]
    fn configured_metrics_have_fixed_order_and_disabled_metrics_are_absent() {
        let config = Config {
            display: Display {
                cpu: false,
                memory: true,
                swap: true,
            },
        };
        assert_eq!(
            super::format_configured(&config, Some(12.0), Some(43.0), Some(0)),
            "MEM  43% SWP   0.0G"
        );
        assert_eq!(
            super::format_configured(&Config::default(), Some(12.0), Some(43.0), None),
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
}
