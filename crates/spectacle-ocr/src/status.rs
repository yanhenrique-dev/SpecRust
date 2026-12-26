//! OCR engine status and timing constants mirroring `OcrManager` in v1.

/// Default recognition timeout in milliseconds (`m_timeoutTimer->setInterval(30000)`).
pub const OCR_TIMEOUT_MS: i32 = 30_000;
/// Notification history lifetime used to keep the notification action available.
pub const OCR_NOTIFICATION_TIMEOUT_MS: i32 = 180_000;
/// Delay after the last notification expires before releasing the event loop locker.
pub const OCR_NOTIFICATION_RELEASE_DELAY_MS: i32 = 250;

/// `OcrManager::OcrStatus` exposed to QML (`ocrStatus`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum OcrStatus {
    #[default]
    Ready = 0,
    Processing = 1,
    Error = 2,
}

impl OcrStatus {
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Ready),
            1 => Some(Self::Processing),
            2 => Some(Self::Error),
            _ => None,
        }
    }

    pub fn is_processing(self) -> bool {
        self == Self::Processing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_codes_match_upstream_enum() {
        assert_eq!(OcrStatus::Ready.as_i32(), 0);
        assert_eq!(OcrStatus::Processing.as_i32(), 1);
        assert_eq!(OcrStatus::Error.as_i32(), 2);
        assert_eq!(OcrStatus::from_i32(0), Some(OcrStatus::Ready));
        assert_eq!(OcrStatus::from_i32(1), Some(OcrStatus::Processing));
        assert_eq!(OcrStatus::from_i32(2), Some(OcrStatus::Error));
        assert_eq!(OcrStatus::from_i32(3), None);
        assert_eq!(OcrStatus::from_i32(-1), None);
    }

    #[test]
    fn default_status_is_ready_like_cpp_member_initializer() {
        assert_eq!(OcrStatus::default(), OcrStatus::Ready);
        assert!(OcrStatus::Processing.is_processing());
        assert!(!OcrStatus::Ready.is_processing());
        assert!(!OcrStatus::Error.is_processing());
    }

    #[test]
    fn timing_constants_match_upstream() {
        assert_eq!(OCR_TIMEOUT_MS, 30_000);
        assert_eq!(OCR_NOTIFICATION_TIMEOUT_MS, 180_000);
        assert_eq!(OCR_NOTIFICATION_RELEASE_DELAY_MS, 250);
    }
}
