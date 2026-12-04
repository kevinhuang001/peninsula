//! Shared blocking HTTP client policy for extension workers.
use reqwest::blocking::Client;
use std::time::Duration;

#[derive(Clone)]
pub struct HttpClient(Client);

impl HttpClient {
    pub fn new(
        connect_timeout: Duration,
        timeout: Duration,
        user_agent: &str,
    ) -> Result<Self, reqwest::Error> {
        client(connect_timeout, timeout, user_agent).map(Self)
    }
    pub fn get(&self, url: &str) -> reqwest::blocking::RequestBuilder {
        self.0.get(url)
    }
    pub fn post(&self, url: &str) -> reqwest::blocking::RequestBuilder {
        self.0.post(url)
    }
    pub fn inner(&self) -> &Client {
        &self.0
    }
}

pub fn client(
    connect_timeout: Duration,
    timeout: Duration,
    user_agent: &str,
) -> Result<Client, reqwest::Error> {
    Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(timeout)
        .user_agent(user_agent)
        .build()
}

/// Run an asynchronous HTTP transaction on an SDK worker. Cancellation drops
/// the transaction future, including any requests still reading headers or bodies.
pub fn run_cancellable<T>(
    cancellation: &crate::execution::tasks::CancellationToken,
    transaction: impl std::future::Future<Output = T>,
) -> std::io::Result<Option<T>> {
    use futures_util::future::{select, Either};
    if cancellation.is_cancelled() {
        return Ok(None);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(async {
        let canceled = async {
            while !cancellation.is_cancelled() {
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
        };
        match select(Box::pin(canceled), Box::pin(transaction)).await {
            Either::Left(_) => None,
            Either::Right((value, _)) if !cancellation.is_cancelled() => Some(value),
            Either::Right(_) => None,
        }
    });
    runtime.shutdown_timeout(Duration::from_millis(50));
    Ok(result)
}

#[cfg(test)]
mod tests;
