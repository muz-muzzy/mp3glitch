# Third-party software

The ready-made MP3Glitch builds ship these programs unmodified, so no separate installation is needed.
MP3Glitch itself only runs them as separate processes (pipes) and links nothing from them.

| Component | License | Source |
|---|---|---|
| **FFmpeg** (GPL build with libx264, libmp3lame, libopus, …) | GPL v2+ (some parts LGPL) | <https://ffmpeg.org/download.html> · Windows/Linux builds: <https://github.com/BtbN/FFmpeg-Builds> · macOS: Homebrew `ffmpeg` and its dependencies |
| **SoX 14.4.2** (minimal static build: raw I/O and built-in effects; built by `packaging/build_sox.sh`) | GPL v2+ / LGPL v2.1+ | <https://sourceforge.net/projects/sox/> |

The full licence texts are available at the links above and at <https://www.gnu.org/licenses/>. On request
(open an issue at <https://github.com/muz-muzzy/mp3glitch>) the exact source versions used for a release can be provided.

Using system tools instead: a build without the `bundle-tools` feature looks for `ffmpeg` and `sox` next to the
executable, then in the usual install folders and `PATH`.
