//! A worker's owner cancels and joins it before reporting Stopped.
use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread::JoinHandle,
    time::Duration,
};

pub struct Worker<T> {
    pub updates: Receiver<T>,
    latest: Option<super::latest::LatestReceiver<T>>,
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
}
impl<T: Send + 'static> Worker<T> {
    #[cfg(any(test, feature = "test-support"))]
    pub fn from_receiver(updates: Receiver<T>) -> Self {
        let (stop, _) = mpsc::channel();
        Self {
            updates,
            latest: None,
            stop,
            thread: None,
        }
    }
    pub fn take(&self) -> Option<T> {
        self.latest
            .as_ref()
            .and_then(|rx| rx.take())
            .or_else(|| self.updates.try_iter().last())
    }
    pub fn try_recv(&self) -> Result<T, mpsc::TryRecvError> {
        self.updates.try_recv()
    }
    pub fn spawn_scoped(
        tasks: &crate::execution::tasks::TaskScope,
        name: &str,
        interval: Duration,
        mut sample: impl FnMut() -> T + Send + 'static,
    ) -> std::io::Result<Self> {
        let (sender, updates) = mpsc::channel();
        let (stop, stopped) = mpsc::channel();
        tasks.spawn(name, move |cancel| {
            while !cancel.is_cancelled() && stopped.try_recv() == Err(mpsc::TryRecvError::Empty) {
                if sender.send(sample()).is_err() || cancel.wait(interval) {
                    break;
                }
            }
        })?;
        Ok(Self {
            updates,
            latest: None,
            stop,
            thread: None,
        })
    }

    pub fn spawn_scoped_latest(
        tasks: &crate::execution::tasks::TaskScope,
        name: &str,
        interval: Duration,
        mut sample: impl FnMut(&crate::execution::tasks::CancellationToken) -> T + Send + 'static,
    ) -> std::io::Result<Self> {
        let (sender, latest) = super::latest::channel();
        let (_, updates) = mpsc::channel();
        let (stop, stopped) = mpsc::channel();
        tasks.spawn(name, move |cancel| {
            while !cancel.is_cancelled() && stopped.try_recv() == Err(mpsc::TryRecvError::Empty) {
                let started = std::time::Instant::now();
                if !sender.send(sample(&cancel))
                    || cancel.wait(interval.saturating_sub(started.elapsed()))
                {
                    break;
                }
            }
        })?;
        Ok(Self {
            updates,
            latest: Some(latest),
            stop,
            thread: None,
        })
    }

    #[cfg(test)]
    pub fn spawn(
        name: &str,
        interval: Duration,
        mut sample: impl FnMut() -> T + Send + 'static,
    ) -> Self {
        let (sender, updates) = mpsc::channel();
        let (stop, cancelled) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || loop {
                if cancelled.try_recv().is_ok() {
                    break;
                }
                if sender.send(sample()).is_err() {
                    break;
                }
                if cancelled.recv_timeout(interval) != Err(mpsc::RecvTimeoutError::Timeout) {
                    break;
                }
            })
            .expect("spawn extension worker");
        Self {
            updates,
            latest: None,
            stop,
            thread: Some(thread),
        }
    }
}
impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests;
