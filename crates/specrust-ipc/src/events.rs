//! Event queue shared by the D-Bus interfaces and the application actor.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use zbus::zvariant::OwnedValue;

use crate::interface::DbusCommand;

#[derive(Debug, Clone, PartialEq)]
pub struct ActivationRequest {
    pub arguments: Vec<String>,
    pub working_directory: String,
    pub platform_data: HashMap<String, OwnedValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRequest {
    pub uris: Vec<String>,
    pub platform_data: HashMap<String, OwnedValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionRequest {
    pub action_name: String,
    pub parameter: Vec<OwnedValue>,
    pub platform_data: HashMap<String, OwnedValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IpcEvent {
    Command(DbusCommand),
    Activation(ActivationRequest),
    OpenRequest(OpenRequest),
    Action(ActionRequest),
}

#[derive(Clone, Default)]
pub struct EventQueue {
    inner: Arc<(Mutex<VecDeque<IpcEvent>>, Condvar)>,
}

impl fmt::Debug for EventQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventQueue")
            .field("len", &self.len())
            .finish()
    }
}

impl EventQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, event: IpcEvent) {
        let (mutex, condvar) = &*self.inner;
        if let Ok(mut queue) = mutex.lock() {
            queue.push_back(event);
            condvar.notify_one();
        }
    }

    pub fn try_pop(&self) -> Option<IpcEvent> {
        let (mutex, _) = &*self.inner;
        mutex.lock().ok()?.pop_front()
    }

    /// Wait up to `timeout` for the next event.
    pub fn wait_timeout(&self, timeout: Duration) -> Option<IpcEvent> {
        let (mutex, condvar) = &*self.inner;
        let guard = mutex.lock().ok()?;
        let (mut guard, _) = condvar
            .wait_timeout_while(guard, timeout, |q| q.is_empty())
            .ok()?;
        guard.pop_front()
    }

    pub fn drain(&self) -> Vec<IpcEvent> {
        let (mutex, _) = &*self.inner;
        let mut guard = match mutex.lock() {
            Ok(guard) => guard,
            Err(_) => return Vec::new(),
        };
        guard.drain(..).collect()
    }

    pub fn len(&self) -> usize {
        let (mutex, _) = &*self.inner;
        mutex.lock().map(|queue| queue.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interface::TriBool;

    #[test]
    fn queue_preserves_fifo_order_and_drains() {
        let queue = EventQueue::new();
        assert!(queue.is_empty());
        queue.push(IpcEvent::Command(DbusCommand::FullScreen {
            include_pointer: TriBool::UseSetting,
        }));
        queue.push(IpcEvent::Command(DbusCommand::OpenWithoutScreenshot));
        assert_eq!(queue.len(), 2);
        let first = queue.try_pop().unwrap();
        assert!(matches!(
            first,
            IpcEvent::Command(DbusCommand::FullScreen { .. })
        ));
        let rest = queue.drain();
        assert_eq!(
            rest,
            vec![IpcEvent::Command(DbusCommand::OpenWithoutScreenshot)]
        );
        assert!(queue.try_pop().is_none());
    }

    #[test]
    fn wait_timeout_returns_when_pushed_from_another_thread() {
        let queue = EventQueue::new();
        let producer = queue.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            producer.push(IpcEvent::Command(DbusCommand::StartAgent));
        });
        let event = queue.wait_timeout(Duration::from_secs(1));
        handle.join().unwrap();
        assert_eq!(event, Some(IpcEvent::Command(DbusCommand::StartAgent)));
        assert!(queue.wait_timeout(Duration::from_millis(10)).is_none());
    }
}
