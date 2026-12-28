//! AppActor keepalive counters (`SYS-22`): equivalent of the C++
//! `QEventLoopLocker` held while notifications, recording or OCR are active.
#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeepaliveKind {
    Notification,
    Recording,
    Ocr,
}

impl KeepaliveKind {
    pub const ALL: [KeepaliveKind; 3] = [
        KeepaliveKind::Notification,
        KeepaliveKind::Recording,
        KeepaliveKind::Ocr,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            KeepaliveKind::Notification => "notification",
            KeepaliveKind::Recording => "recording",
            KeepaliveKind::Ocr => "ocr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeepaliveCounters {
    notification: u32,
    recording: u32,
    ocr: u32,
}

impl KeepaliveCounters {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self, kind: KeepaliveKind) -> u32 {
        match kind {
            KeepaliveKind::Notification => self.notification,
            KeepaliveKind::Recording => self.recording,
            KeepaliveKind::Ocr => self.ocr,
        }
    }

    pub fn acquire(&mut self, kind: KeepaliveKind) -> u32 {
        let counter = match kind {
            KeepaliveKind::Notification => &mut self.notification,
            KeepaliveKind::Recording => &mut self.recording,
            KeepaliveKind::Ocr => &mut self.ocr,
        };
        *counter = counter.saturating_add(1);
        *counter
    }

    pub fn release(&mut self, kind: KeepaliveKind) -> u32 {
        let counter = match kind {
            KeepaliveKind::Notification => &mut self.notification,
            KeepaliveKind::Recording => &mut self.recording,
            KeepaliveKind::Ocr => &mut self.ocr,
        };
        *counter = counter.saturating_sub(1);
        *counter
    }

    pub fn is_active(&self) -> bool {
        self.total() > 0
    }

    pub fn total(&self) -> u32 {
        self.notification + self.recording + self.ocr
    }

    pub fn active_kinds(&self) -> Vec<KeepaliveKind> {
        KeepaliveKind::ALL
            .into_iter()
            .filter(|kind| self.count(*kind) > 0)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_acquire_release_and_report_active_kinds() {
        let mut counters = KeepaliveCounters::new();
        assert!(!counters.is_active());
        assert_eq!(counters.total(), 0);
        assert!(counters.active_kinds().is_empty());

        assert_eq!(counters.acquire(KeepaliveKind::Notification), 1);
        assert_eq!(counters.acquire(KeepaliveKind::Notification), 2);
        assert_eq!(counters.acquire(KeepaliveKind::Ocr), 1);
        assert_eq!(counters.count(KeepaliveKind::Recording), 0);
        assert!(counters.is_active());
        assert_eq!(counters.total(), 3);
        assert_eq!(
            counters.active_kinds(),
            vec![KeepaliveKind::Notification, KeepaliveKind::Ocr]
        );

        assert_eq!(counters.release(KeepaliveKind::Notification), 1);
        assert_eq!(counters.release(KeepaliveKind::Notification), 0);
        assert_eq!(counters.release(KeepaliveKind::Notification), 0);
        assert_eq!(counters.total(), 1);
        assert_eq!(counters.release(KeepaliveKind::Ocr), 0);
        assert!(!counters.is_active());
        assert_eq!(KeepaliveKind::Recording.name(), "recording");
    }
}
