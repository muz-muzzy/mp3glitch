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

## rust-glass

The UI uses a modified copy of [rust-glass 0.4.0](https://github.com/MasterKPG/rust-glass/tree/92ca11a5902f4804cac4dda4d287b0f44c18914d), distributed under the MIT license. The source tree also contains the alternative Apache-2.0 license.

MIT License

Copyright (c) 2026 Mohammad Amara

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
