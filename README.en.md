[Русская версия](README.md)

# MP3Glitch

![MP3Glitch](assets/screenshot.png)

https://github.com/user-attachments/assets/f428ef90-5928-4adc-8c9c-2872cac16cba

**Real-time image databending through audio codecs.** The picture becomes raw pixels → mono u8 audio → encoded as MP3 / Opus / AAC → decoded → (optionally) run through a SoX chain → turned back into an image. The codec's artifacts *are* the glitch art.

**1.2.0:** native glass panels float over a full-window canvas. Pinch or Cmd/Ctrl-scroll to zoom at the pointer. Drag with the middle or right button to pan, right-click for the context menu. **Pixel** switches to nearest-neighbor sampling; **1:1** maps image pixels to physical display pixels. Use **F6** for focus mode, **Esc** to return. Presets can be searched.

## Features

- **Codecs:** MP3, Opus, AAC; tweak bitrate, `pix_fmt`, sample rate and Output Rate (row skew).
- **SoX rack:** an effect chain applied to the decoded audio — echo, phaser, flanger, reverb, overdrive, chorus, tremolo, pitch, compand, allpass, lowpass, highpass, bandreject, sinc, contrast, downsample, upsample (rack order = chain order; filter frequencies are clamped below Nyquist automatically).
- **Real-time:** the heavy stage (codec + SoX) is cached; channel shifts, Global Shift and Byte Crush run in memory on every slider move. Everything works at full resolution.
- **Adjustment layers and masks:** a stack of layers, each with its own glitch parameters, visibility and opacity, blended over the layers below. A layer mask is a **Frame** (rectangle), **Lasso** or **Brush**, with **Feather** and **Invert**; masks can be dragged on the canvas. Layers can be added, duplicated, reordered, hidden, deleted, copied and pasted.
- **Randomize:** Balanced / Analog / Chaos modes plus **Custom**, with a configurable randomization menu (bitrate/rate ranges, shift chances and amplitudes, Byte Crush, SoX effect chance); per-parameter locks; random mask zones: up to 30 zones, a zone size range and a shape choice (Mixed, Rect, Blob, Crack, Dust, Bars, Shards); and a **Clear** button.
- **Before / After:** split-screen on the canvas, or hold `Space` to see the original.
- **Waveform and RGB histogram** of the decoded signal.
- **Animation:** export seamless looping **GIF** and **MP4**; export resolution `Original`, `1080p`, `720p` or `480p`; speed modes `Fast` (in-memory parameters only, no codec or SoX) and `Full` (codec + SoX re-run for every frame); motion style `Smooth` (sine) or `Glitch` (chaotic). Unlocked parameters and masks oscillate over time, masks morph smoothly (Warp / SDF Morph / Shift). Rendering limits parallelism based on frame size; on macOS MP4 is encoded with VideoToolbox (falling back to `libx264`), and a finished GIF opens in Quick Look.
- **Undo / Redo:** up to 100 steps (subject to memory budget), including preset operations.
- **Trackpad:** two-finger scroll changes a slider only while `Option`/`Alt` or `Shift` is held (so accidental scrolling of the panels doesn't disturb settings); `Shift` = ×10/×50, double-click resets; canvas zoom and pan.
- **Presets:** save, overwrite, rename, duplicate, import/export JSON via the clipboard (layers are stored in the preset).
- **Interface:** light and dark themes, RU / EN language switch, UI scale.
- Paste/copy images from/to the clipboard, save as JPG/PNG.

## Installation

The prebuilt releases are **fully self-contained**: `ffmpeg` and `sox` are bundled inside, nothing else needs to be installed. Download the file for your platform from [Releases](../../releases).

- **macOS** — `MP3Glitch-macos-apple-silicon.dmg` (M1/M2/M3/M4) or `MP3Glitch-macos-intel.dmg`. Open the image and drag `MP3Glitch.app` to `Applications`. `ffmpeg`, `sox` and their libraries live inside the `.app`. Builds are ad-hoc signed, so macOS may refuse to open the app on first launch: right-click → "Open" → "Open", or remove the quarantine flag in Terminal:
  ```sh
  xattr -cr /Applications/MP3Glitch.app
  ```
- **Windows** — unzip `MP3Glitch-windows-x64.zip` and run `mp3glitch.exe`. It is a single file you can put anywhere; on first launch the tools are unpacked to `%LOCALAPPDATA%\mp3glitch\bin\<version>\`.
- **Linux** — unpack `MP3Glitch-linux-x64.tar.gz` and run `./mp3glitch`. A single file; the tools are unpacked to `~/.cache/mp3glitch/bin/<version>/`.

The bundled `ffmpeg` (GPL build) and `sox` are third-party programs with their own licenses, see [THIRD_PARTY.md](THIRD_PARTY.md).

## Building from source

Use current stable Rust and a GPU with Metal, Vulkan or DirectX 12. The local `rust-glass` fork is included in `vendor/rust-glass`; no sibling checkout is required.

```sh
cargo build --release
./target/release/mp3glitch
```
On Linux you need dev packages: `libgtk-3-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`, etc. (full list in `.github/workflows/release.yml`).

A build without the `bundle-tools` feature (the default) uses system `ffmpeg` and `sox`: it looks next to the executable first, then in the standard folders and `PATH`. A build with `--features bundle-tools` embeds the `bundled_tools/tools.zip` archive (`ffmpeg` + `sox`) into the binary.

### Installing ffmpeg and sox for a plain build

**macOS** (Homebrew):
```sh
brew install ffmpeg sox
```

**Windows** (winget or Chocolatey):
```powershell
winget install Gyan.FFmpeg
winget install ChrisBagwell.SoX
# or: choco install ffmpeg sox.portable
```
Make sure `ffmpeg.exe` and `sox.exe` are on your `PATH`.

**Linux:**
```sh
sudo apt install ffmpeg sox libsox-fmt-all      # Debian / Ubuntu
sudo dnf install ffmpeg sox                     # Fedora (ffmpeg from RPM Fusion)
sudo pacman -S ffmpeg sox                       # Arch
```

## Shortcuts

(on Windows/Linux `Cmd` = `Ctrl`; all shortcuts are configurable in Settings)

| Action | Keys |
|---|---|
| Randomize | `Cmd+R` |
| Undo / Redo | `Cmd+Z` / `Cmd+Shift+Z` |
| Copy result | `Cmd+C` |
| Save file | `Cmd+S` |
| Show original | `Space` (hold) |
| Reset canvas zoom | `Cmd+Shift+0` |
| Left / right panel | `Cmd+[` / `Cmd+]` |
| UI Scale | `Cmd+=` / `Cmd+-` / `Cmd+0` |

## Config

`~/.config/mp3glitch/presets.json` and `settings.json`. Results are saved to `~/Pictures/glitched`.
