[Русская версия](README.md)

# MP3Glitch

![MP3Glitch](assets/screenshot.png)

**Real-time image databending through audio codecs.** The picture becomes raw pixels → mono u8 audio → encoded as MP3 / Opus / AAC → decoded → (optionally) run through a SoX chain → turned back into an image. The codec's artifacts *are* the glitch art.

## Features

- **Codecs:** MP3, Opus, AAC; tweak bitrate, `pix_fmt`, sample rate and Output Rate (row skew).
- **SoX rack:** arbitrary effect chain (flanger, phaser, …) applied to the decoded audio.
- **Real-time:** the heavy stage (codec + SoX) is cached; channel shifts, Global Shift and Byte Crush run in memory on every slider move.
- **Randomize:** Balanced / Analog / Chaos modes, per-parameter locks, and a **Clear** button that resets all parameters.
- **Undo / Redo:** 100 steps, including preset operations.
- **Trackpad:** two-finger scroll over a slider changes its value (swipe up = increase), `Shift` = ×10/×50, double-click resets; canvas zoom and pan.
- **Presets:** save, overwrite, rename, duplicate, import/export JSON via the clipboard.
- Paste/copy images from/to the clipboard, save as JPG/PNG.

## Installing dependencies

`ffmpeg` and `sox` are required (the app looks in standard folders and `PATH`).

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

## Installation

Download the archive for your platform from [Releases](../../releases). macOS builds are ad-hoc signed: on first launch right-click → "Open".

## Building from source

```sh
cargo build --release
./target/release/mp3glitch
```
On Linux you need dev packages: `libgtk-3-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`, etc. (full list in `.github/workflows/release.yml`).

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
