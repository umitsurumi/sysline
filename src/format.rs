pub fn format_line(cpu: Option<f32>, mem: Option<f32>) -> String {
    format!("CPU {:>3}% MEM {:>3}%", field(cpu), field(mem))
}

fn field(value: Option<f32>) -> String {
    match value.filter(|v| !v.is_nan()) {
        Some(v) => (v.clamp(0.0, 100.0).round() as u8).to_string(),
        None => "--".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::format_line;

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
