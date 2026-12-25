use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};

use crate::error::Error;

const NO_SIGNAL: usize = 0;

/// Remembers the signal that asked the program to stop.
pub struct Interrupt {
    signal: Arc<AtomicUsize>,
}

impl Interrupt {
    /// Tasks live in their own process groups and do not see Ctrl+C, so the program
    /// has to stay alive after a signal and stop them itself.
    pub fn listen() -> Result<Self, Error> {
        let received = Arc::new(AtomicUsize::new(NO_SIGNAL));
        for signal in [SIGHUP, SIGINT, SIGQUIT, SIGTERM] {
            signal_hook::flag::register_usize(signal, Arc::clone(&received), signal.unsigned_abs() as usize)
                .map_err(|cause| Error::new(format!("cannot listen for interrupt signals: {cause}")))?;
        }
        Ok(Self { signal: received })
    }

    pub fn received(&self) -> Option<u8> {
        match self.signal.load(Ordering::Relaxed) {
            NO_SIGNAL => None,
            signal => Some(u8::try_from(signal).unwrap_or(u8::MAX)),
        }
    }
}
