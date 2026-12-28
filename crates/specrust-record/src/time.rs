//! Port of `SpectacleCore::timeFromMilliseconds` (KFormat duration with
//! `FoldHours` below one hour).

/// Formats a duration as `MM:SS` below one hour, otherwise `HH:MM:SS`.
/// Negative values and sub-second remainders clamp/truncate to zero.
pub fn format_duration(milliseconds: i64) -> String {
    let total_seconds = milliseconds.max(0) / 1_000;
    let hours = total_seconds / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_and_negative_format_as_zero() {
        assert_eq!(format_duration(0), "00:00");
        assert_eq!(format_duration(-5), "00:00");
        assert_eq!(format_duration(-65_000), "00:00");
    }

    #[test]
    fn subsecond_is_truncated() {
        assert_eq!(format_duration(999), "00:00");
        assert_eq!(format_duration(1_999), "00:01");
    }

    #[test]
    fn below_one_hour_folds_hours() {
        assert_eq!(format_duration(65_000), "01:05");
        assert_eq!(format_duration(3_599_000), "59:59");
    }

    #[test]
    fn one_hour_or_more_includes_hours() {
        assert_eq!(format_duration(3_600_000), "01:00:00");
        assert_eq!(format_duration(3_665_000), "01:01:05");
        assert_eq!(format_duration(36_000_000), "10:00:00");
        assert_eq!(format_duration(360_000_000), "100:00:00");
    }
}
