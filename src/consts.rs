
/// Interface scale limits (fraction) and keyboard step.
pub const UI_SCALE_MIN: f32 = 0.5;
pub const UI_SCALE_MAX: f32 = 2.0;
pub const UI_SCALE_STEP: f32 = 0.05;
/// Debounce for parameters that need a new codec/SoX pass (stage 1).
pub const DEBOUNCE_MS: u64 = 120;
/// SoX `phaser` accepts mod_speed only within 0.1..=2 Hz.
pub const PH_SPEED: (f32, f32) = (0.1, 2.0);
pub const MAX_TEX: u32 = 8192;
/// Manual Output Rate range around Input Rate, in Hz.
pub const OUT_RATE_SPAN: i64 = 150;
/// Side-panel widths (outer, including frame): defaults and hard limits for the resize handles.
pub const LEFT_W: f32 = 280.0;
pub const RIGHT_W: f32 = 245.0;
pub const LEFT_MIN: f32 = 260.0;
pub const LEFT_MAX: f32 = 360.0;
pub const RIGHT_MIN: f32 = 225.0;
pub const RIGHT_MAX: f32 = 340.0;
/// Sample rates accepted by libmp3lame and the aac encoder.
pub const STD_RATES: [u32; 9] = [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000];
pub const PIX_FMTS: [&str; 6] = ["gbrp", "yuv444p", "yuv420p", "rgb24", "bgr24", "gray"];

