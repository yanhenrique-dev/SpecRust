//! Port of `frameBytes`/`availableFrames` from `VideoPlatformWayland.cpp`.

/// 8 bits × 4 channels (the recorder always uses 4 bytes per pixel).
pub const FRAME_BYTES_PER_PIXEL: u64 = 4;
/// Default max frame buffer when memory info is unavailable.
pub const FRAME_BUDGET_DEFAULT_MAX_FRAMES: u32 = 50;
/// Minimum max frame buffer (`std::max(3.0, ...)`).
pub const FRAME_BUDGET_MIN_FRAMES: u32 = 3;
/// The recorder budget is re-evaluated every 5 s (`m_memoryTimer.start(5000)`).
pub const FRAME_BUDGET_RECHECK_MS: u64 = 5_000;

/// `frameBytes(QSize)`: `max(0, width * height * 4)`.
pub fn frame_bytes(width: i32, height: i32) -> u64 {
    (width.max(0) as u64)
        .saturating_mul(height.max(0) as u64)
        .saturating_mul(FRAME_BYTES_PER_PIXEL)
}

/// `availableFrames(int frameBytes)`: 50 when memory is unavailable or the
/// frame size is non-positive; otherwise `max(3, floor(0.75 * available /
/// frameBytes))` using integer arithmetic to match the double→int truncation.
pub fn available_frames(frame_bytes: u64, available_physical_bytes: Option<u64>) -> u32 {
    let Some(available) = available_physical_bytes else {
        return FRAME_BUDGET_DEFAULT_MAX_FRAMES;
    };
    if frame_bytes == 0 {
        return FRAME_BUDGET_DEFAULT_MAX_FRAMES;
    }
    let numerator = available as u128 * 3;
    let denominator = frame_bytes as u128 * 4;
    let frames = numerator / denominator;
    let clamped = frames
        .max(FRAME_BUDGET_MIN_FRAMES as u128)
        .min(u32::MAX as u128);
    clamped as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_bytes_is_width_times_height_times_four() {
        assert_eq!(frame_bytes(1920, 1080), 1920 * 1080 * 4);
        assert_eq!(frame_bytes(1, 1), 4);
        assert_eq!(frame_bytes(0, 1080), 0);
        assert_eq!(frame_bytes(-10, 1080), 0);
        assert_eq!(frame_bytes(1920, -1), 0);
    }

    #[test]
    fn missing_memory_or_invalid_frame_size_falls_back_to_50() {
        assert_eq!(available_frames(1920 * 1080 * 4, None), 50);
        assert_eq!(available_frames(0, Some(8_000_000_000)), 50);
        assert_eq!(available_frames(1024, None), 50);
    }

    #[test]
    fn budget_uses_75_percent_available_memory() {
        // 0.75 * 40_000 / 1_000 = 30
        assert_eq!(available_frames(1_000, Some(40_000)), 30);
        // 0.75 * 8_000 / 1_000 = 6
        assert_eq!(available_frames(1_000, Some(8_000)), 6);
        // Truncation matches C++ double -> int conversion.
        // 0.75 * 41_333 / 1_000 = 30.99975 -> 30
        assert_eq!(available_frames(1_000, Some(41_333)), 30);
        // 0.75 * 41_334 / 1_000 = 31.0005 -> 31
        assert_eq!(available_frames(1_000, Some(41_334)), 31);
    }

    #[test]
    fn budget_never_goes_below_three_frames() {
        assert_eq!(available_frames(1_000_000, Some(0)), 3);
        assert_eq!(available_frames(1_000_000, Some(1)), 3);
        // 0.75 * 4000 / 1000 = 3 exact
        assert_eq!(available_frames(1_000, Some(4_000)), 3);
        // 0.75 * 3999 / 1000 = 2.99925 -> clamped to 3
        assert_eq!(available_frames(1_000, Some(3_999)), 3);
    }

    #[test]
    fn budget_clamps_to_u32_max_for_huge_memory() {
        assert_eq!(available_frames(4, Some(u64::MAX)), u32::MAX);
    }

    #[test]
    fn recheck_interval_matches_cpp_memory_timer() {
        assert_eq!(FRAME_BUDGET_RECHECK_MS, 5_000);
        assert_eq!(FRAME_BUDGET_DEFAULT_MAX_FRAMES, 50);
        assert_eq!(FRAME_BUDGET_MIN_FRAMES, 3);
    }
}
