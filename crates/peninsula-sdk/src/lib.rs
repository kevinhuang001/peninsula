//! In-process services for Peninsula extensions.
//!
//! The SDK is a convenience boundary, not a sandbox. Built-in extensions keep
//! their normal process and filesystem permissions while sharing consistent
//! storage, secret, process, task, and host-service APIs.

pub mod diagnostics;
pub mod execution;
mod lifecycle;
pub mod network;
pub mod security;
pub mod storage;

pub use lifecycle::{ExtensionContext, HostContext};
