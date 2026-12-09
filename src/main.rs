//! MP3Glitch — native GUI (eframe + wgpu/Metal) for the mp3glitch pipeline.
//!
//! Pipeline: image -> raw pixels -> (u8 mono audio) -> codec -> decode -> [sox] (stage 1, cached) -> shifts/crush (stage 2, in memory) -> raw pixels -> RGB.
//! All heavy work runs on a background worker; stale jobs are dropped via a generation counter.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod anim;
mod app;
mod clipboard;
mod consts;
mod engine;
mod history;
mod icons;
mod i18n;
mod layers;
mod params;
mod pixels;
mod scope;
mod presets;
mod settings;
mod source;
mod theme;
mod tools;
mod widgets;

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

pub use eframe::egui::{self, Color32, Key, Pos2, Rect, Sense, TextureHandle, TextureOptions, Vec2};
pub use serde::{Deserialize, Serialize};

pub use anim::*;
pub use app::*;
pub use clipboard::*;
pub use consts::*;
pub use engine::*;
pub use history::*;
pub use icons::*;
pub use i18n::*;
pub use layers::*;
pub use params::*;
pub use pixels::*;
pub use scope::*;
pub use presets::*;
pub use settings::*;
pub use source::*;
pub use theme::*;
pub use tools::*;
pub use widgets::*;

fn main() -> eframe::Result {
    // Without an explicit icon eframe replaces the Dock icon with its own logo.
    let icon = image::load_from_memory(include_bytes!("../assets/icon.png")).ok().map(|i| {
        let r = i.to_rgba8();
        egui::IconData { width: r.width(), height: r.height(), rgba: r.into_raw() }
    });
    let mut vp = egui::ViewportBuilder::default()
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([900.0, 560.0])
        .with_title("MP3Glitch")
        .with_transparent(false)
        .with_drag_and_drop(true);
    #[cfg(target_os = "macos")]
    {
        vp = vp.with_fullsize_content_view(true).with_title_shown(false).with_titlebar_shown(false);
    }
    if let Some(i) = icon {
        vp = vp.with_icon(Arc::new(i));
    }
    let opts = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Wgpu, ..Default::default() };
    eframe::run_native("MP3Glitch", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
