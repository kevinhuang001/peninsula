//! In-process services for Peninsula extensions.
//!
//! The SDK is a convenience boundary, not a sandbox. Built-in extensions keep
//! their normal process and filesystem permissions while sharing consistent
//! storage, secret, process, task, and host-service APIs.

pub mod auth;
pub mod cache;
mod context;
pub mod diagnostics;
pub mod http;
pub mod i18n;
mod latest;
mod lifecycle;
pub mod process;
pub mod resources;
pub mod secrets;
pub mod settings;
pub mod storage;
pub mod system;
pub mod tasks;
pub mod worker;

pub use context::SdkContext;
pub use lifecycle::{ExtensionContext, HostContext};

use peninsula_contracts as contracts;
use peninsula_platform as platform;
