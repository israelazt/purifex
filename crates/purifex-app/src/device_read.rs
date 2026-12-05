//! The reading of the devices off the thread of the window, for the page of fixes: Windows
//! takes a moment to list them. One at a time; the result is picked up by polling.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use purifex_domain::device::Device;
use purifex_domain::ports::SystemInventory;

type Found = Result<Vec<Device>, String>;

/// What reads the devices on another thread.
pub type SharedInventory = Arc<dyn SystemInventory + Send + Sync>;

#[derive(Default)]
pub struct DeviceRead {
    source: Option<SharedInventory>,
    running: Option<Receiver<Found>>,
}

/// What a poll found.
#[derive(Debug, PartialEq)]
pub enum Polled {
    /// There is nothing to read with apart: it must be read here.
    Here,
    Working,
    Done(Found),
}

impl DeviceRead {
    pub fn new(source: SharedInventory) -> Self {
        Self {
            source: Some(source),
            running: None,
        }
    }

    /// Starts reading if nothing is being read, and says what has come. It never waits.
    pub fn poll(&mut self) -> Polled {
        let Some(source) = self.source.clone() else {
            return Polled::Here;
        };
        let Some(receive) = &self.running else {
            return self.start(source);
        };
        let found = match receive.try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return Polled::Working,
            Err(TryRecvError::Disconnected) => {
                Err("la lectura de dispositivos terminó sin resultado".into())
            }
        };
        self.running = None;
        Polled::Done(found)
    }

    fn start(&mut self, source: SharedInventory) -> Polled {
        let (send, receive) = channel();
        let spawned = std::thread::Builder::new()
            .name("devices".into())
            .spawn(move || {
                // The window may be closed while it works: nobody listening is fine.
                let _ = send.send(source.devices());
            });
        match spawned {
            Ok(_) => {
                self.running = Some(receive);
                Polled::Working
            }
            Err(e) => Polled::Done(Err(format!("no se pudieron leer los dispositivos: {e}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    struct Slow(u64);

    impl SystemInventory for Slow {
        fn devices(&self) -> Found {
            std::thread::sleep(Duration::from_millis(self.0));
            Ok(vec![])
        }
    }

    #[test]
    fn without_a_source_the_devices_are_read_where_they_are_asked_for() {
        assert_eq!(DeviceRead::default().poll(), Polled::Here);
    }

    #[test]
    fn a_slow_reading_never_holds_the_one_who_asks() {
        let mut read = DeviceRead::new(Arc::new(Slow(120)));
        let began = Instant::now();
        assert_eq!(read.poll(), Polled::Working);
        assert!(began.elapsed() < Duration::from_millis(50));
        let mut found = Polled::Working;
        while found == Polled::Working && began.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
            found = read.poll();
        }
        assert_eq!(found, Polled::Done(Ok(vec![])));
    }
}
