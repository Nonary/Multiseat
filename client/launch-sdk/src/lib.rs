//! Trusted linked launch actions. The client owns authentication, library
//! selection, session transport and retries. No client internals are required.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub type Config = BTreeMap<String, Value>;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Setting {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub help: String,
    pub kind: String,
    pub default: Value,
    pub min: Option<i64>,
    pub max: Option<i64>,
    #[serde(default)]
    pub choices: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub provider: String,
    pub id: String,
    pub client: String,
    pub version: u16,
    pub capability: String,
}

/// Return a row directly or request one lookup on the current address.
/// The client owns pairing and I/O, then calls render with the outcome.
/// None means unpaired. Incompatible peers yield an empty feature list.
pub enum LibraryRow {
    Ready(String),
    PairedPort {
        port: u16,
        render: fn(u16, Result<Option<Vec<Feature>>>) -> String,
    },
}

pub type Project = fn(&[Feature], u16, Option<&Config>) -> Option<LibraryRow>;

pub struct Module {
    pub id: &'static str,
    pub name: &'static str,
    pub contract: &'static str,
    pub version: &'static str,
    pub fields: Option<fn() -> Vec<Setting>>,
    pub argument_prefix: &'static str,
    pub library_row: Option<Project>,
    /// Selected argument value, library port, validated settings and whether
    /// this invocation allows automatic retries.
    pub prepare: fn(&str, u16, &Config, bool) -> Result<Plan>,
}

pub type Validate = fn(&[Feature]) -> Result<()>;

/// A redirect always checks the selected library first. The client never
/// forwards the original invocation to another session.
pub enum Target {
    Library,
    Status {
        path: &'static str,
        source: Validate,
    },
    PairedPort {
        port: u16,
        source: Validate,
    },
}

#[non_exhaustive]
pub struct Plan {
    pub target: Target,
    pub validate: Validate,
    pub route: Route,
    pub foreground_only: bool,
    /// A reason to require client audio and disallow host speaker fallback.
    pub local_audio: Option<&'static str>,
    pub placement: Option<Placement>,
}

impl Plan {
    pub fn new(route: Route, validate: Validate) -> Self {
        Self {
            route,
            validate,
            target: Target::Library,
            foreground_only: false,
            local_audio: None,
            placement: None,
        }
    }
}

/// Only linked code supplies these values, after resolving the selected action.
/// A different status endpoint alone never implies a retry or a longer wait.
#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub path: fn(bool) -> &'static str,
    pub launch_timeout: Option<std::time::Duration>,
    pub resume_key: Option<&'static str>,
    pub busy_message: &'static str,
    /// Applied only by the client after a confirmed busy response.
    pub retry: Option<Retry>,
}

#[derive(Debug, Clone, Copy)]
pub struct Retry {
    pub stage: &'static str,
    pub delays_secs: &'static [u8],
}

impl Route {
    pub fn new(path: fn(bool) -> &'static str, busy_message: &'static str) -> Self {
        Self {
            path,
            launch_timeout: None,
            resume_key: None,
            busy_message,
            retry: None,
        }
    }
}

pub type Placement = Arc<dyn Fn((u32, u32), (u32, u32)) -> WindowLayout + Send + Sync>;

pub struct WindowLayout {
    pub title: &'static str,
    pub width: u32,
    pub height: u32,
    pub x: u32,
    pub y: u32,
}
