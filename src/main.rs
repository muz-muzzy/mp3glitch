#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod anim;
mod clipboard;
mod consts;
mod editor;
mod engine;
mod glass;
mod history;
mod i18n;
mod jobs;
mod layers;
mod params;
mod pixels;
mod presets;
mod scope;
mod settings;
mod source;
mod tools;

// Shared prelude: every module does `use crate::*;`.
pub use std::collections::BTreeMap;
pub use std::fs;
pub use std::io::{Read, Write};
pub use std::path::{Path, PathBuf};
pub use std::process::{Command, Stdio};
pub use std::sync::atomic::{AtomicU64, Ordering};
pub use std::sync::mpsc::{channel, Receiver, Sender};
pub use std::sync::Arc;
pub use std::time::Instant;

pub use serde::{Deserialize, Serialize};

pub use anim::*;
pub use clipboard::*;
pub use consts::*;
pub use editor::*;
pub use engine::*;
pub use history::*;
pub use i18n::*;
pub use jobs::*;
pub use layers::*;
pub use params::*;
pub use pixels::*;
pub use presets::*;
pub use scope::*;
pub use settings::*;
pub use source::*;
pub use tools::*;

pub type Wake = Arc<dyn Fn() + Send + Sync>;

fn main() -> Result<(), String> {
    glass::run()
}
