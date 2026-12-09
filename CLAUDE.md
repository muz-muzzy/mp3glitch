# MP3Glitch

Интерактивный глитчер (v1.1.1) изображений: RGB → raw-пиксели (выбранный `pix_fmt`) → u8-моно-аудио → кодек (mp3/aac/opus) → декод → опц. SoX-цепочка → raw → RGB.
Стек: Rust 2021, `eframe`/`egui` 0.38 (рендер `wgpu`), внешние `ffmpeg`/`sox` (порядок поиска: папка исполняемого файла → кэш `bundle-tools` → стандартные папки ОС → `PATH`, с учётом `EXE_SUFFIX`; у Finder-запуска урезанный PATH). Релизные сборки автономны: macOS — ffmpeg/sox + dylib внутри `.app/Contents/MacOS`; Windows/Linux — `--features bundle-tools` (по умолчанию выкл.) вшивает `bundled_tools/tools.zip` (в .gitignore, создаётся в CI) и распаковывает в `%LOCALAPPDATA%\mp3glitch\bin\<ver>` / `~/.cache/mp3glitch/bin/<ver>`, `image`, `rfd`, `arboard`, `serde`.
Единственный бинарник: `mp3glitch` (`src/main.rs`). Старый CLI удалён.

## Конвейер (двухэтапный реалтайм, полное разрешение)

- **Этап 1** (кодек + SoX, ffmpeg/sox): ключ `DecKey`; результат кэшируется в воркере (`Cache`). Пересчёт только при смене кодека/bitrate/pix_fmt/rate/out_rate/SoX; в UI дебаунс `DEBOUNCE_MS`=120 мс (`App::schedule/dispatch`). Отмена этапа 1 через `gen_id` (`Job.s1_gen`).
- **Этап 2** (`engine::stage2`, чистая память): Byte Crush, Global Shift, raw→RGB, R/G/B Shift. Идёт на каждое движение слайдера/скролл без ffmpeg/sox.
- **Слои**: `Layers` (снизу вверх, каждый слой блендится поверх результата нижних; первый — поверх оригинала). Воркер хранит `Cache = BTreeMap<layer_id, LayerCache>` (этап 1, результат этапа 2, альфа маски), поэтому слайдер сдвигов пересчитывает только свой слой, а композит — дёшево. Маски — в нормализованных координатах (Rect) или бинарный битмап ≤768 px (лассо/кисть).
- Proxy-рендера нет. История (`History`) хранит `Snap{params, presets}`: Undo откатывает и операции над пресетами (удаление и т.п.), коммит — после 350 мс покоя/отпускания мыши.

## Дерево

```
Cargo.toml / Cargo.lock
README.md (ru), README.en.md, .gitignore
.github/workflows/release.yml   (тег v* → macOS arm64/intel `.dmg`, Windows `.zip`, Linux `.tar.gz`; `workflow_dispatch` = dry-run с артефактами без публикации)
packaging/macos/{Info.plist,MP3Glitch.icns,bundle_libs.sh,dmg_settings.py,dmg_bg*.png,make_dmg_bg.py}   (.app и .dmg в CI: dmgbuild; bundle_libs.sh собирает dylib через install_name_tool → @loader_path)
packaging/build_sox.sh   (минимальный статический sox 14.4.2 из исходников, только raw + эффекты)
THIRD_PARTY.md   (лицензии вшитых ffmpeg GPL / sox)
assets/icon.png, assets/fonts/JetBrainsMono-{Regular,Bold}.ttf   (include_bytes! через ../assets/)
src/
  main.rs       mod-список, prelude (`use crate::*;` в каждом модуле), main(): окно/иконка
  consts.rs     PH_SPEED, MAX_TEX, OUT_RATE_SPAN, LEFT_W/RIGHT_W, STD_RATES, PIX_FMTS, UI_SCALE_*, DEBOUNCE_MS
  tools.rs      TOOL_DIRS (по ОС), find_tool, install_hint, Tools, pipe(), tool_dirs, модуль bundled (feature bundle-tools), no_window (Windows: CREATE_NO_WINDOW), open_external (macOS: .gif → `qlmanage -p`, иначе `open`; Win `cmd /C start`/`explorer /select,`; Linux `xdg-open`)
  source.rs     Rgb, Source (только full), even_crop, make_source, load_source
  layers.rs     Layer/Layers (параметры, видимость, opacity, маска, locks), Mask (Full/Rect/Bitmap, invert, feather), растеризация лассо/кисти, random_zones
  params.rs     Codec, Sox, Params, Rng, Locks, RandMode (Balanced/Analog/Chaos), randomize
  presets.rs    Preset (serde, PartialEq), presets_path, load_presets, write_presets, upsert_preset, unique_name
  i18n.rs       локализация RU/EN: `Tx::Key => (ru, en)`, `tr()`/`trf()`; в текстах «Cmd» → «Ctrl» вне macOS (`plat`)
  icons.rs      векторные иконки (egui Painter)
  scope.rs      Scope (RGB-гистограмма/осциллограмма декодированного сигнала, считается в воркере), draw_scope
  anim.rs       AnimCfg (разрешение max_side, MaskEvolutionMode Warp/Morph(SDF)/Shift), frame_layer (колебание незалоченных параметров/масок по t), spawn: экспорт GIF/MP4 — сквозной пул (кадр×слой) на все ядра, in-memory пайпы (batch), h264_videotoolbox на macOS, композитор пишет кадры в ffmpeg по порядку
  pixels.rs     PixFmt, par_rows, rgb_to_raw/raw_to_rgb, ffmpeg fallback, resample_u8
  engine.rs     Job/Cmd/Msg/RenderErr, DecKey::of, Cache, encode_decode, decode_stage (этап 1), stage2, render, worker
  settings.rs   Action, Shortcut, Settings (ui_scale), expand_tilde/pretty_path, default_save_dir
  history.rs    Snap, History (undo/redo, HISTORY_MAX=100)
  theme.rs      ThemeMode (тёмная/светлая/системная), палитра, bold(), panel_frame, apply_style, setup_fonts
  widgets.rs    card, lock_button, toggle_switch, panel_toggle, param_slider (+SliderOpts/opts: скролл с аккумулятором, Shift ×10/×50, двойной клик = сброс)
  clipboard.rs  percent_decode, clipboard_file (osascript только на macOS; иначе текст-путь/file:// через arboard), clipboard_image
  app.rs        struct App, schedule/dispatch, history, open_path/paste/poll/copy/save, handle_scale_keys, shortcut_actions, run_action, баннер «ffmpeg не найден», ui()
  app/panels.rs left_panel (Randomize+режим, Clear = Params::default(), кодек/rate/shift/sox), right_panel (пресеты с контекстным меню: перезаписать/переименовать/дублировать/JSON/удалить; импорт из буфера)
  app/modal.rs  capture_shortcut, settings_modal (шорткаты, экспорт, UI Scale)
  app/canvas.rs canvas (zoom/pan, оригинал/результат)
```

Модули разделяют общий namespace через `pub use` в `main.rs`; поля `App` приватны, дочерние `app/*` видят их.

## Конфиги (`~/.config/mp3glitch/`)

`presets.json` — массив:
```json
[{"name":"str","bitrate":"21k","pix_fmt":"yuv420p","rate":17500,"sox":"flanger 0 2 15 …","codec":"mp3|aac|opus",
  "shift":0,"r_shift":0,"g_shift":0,"b_shift":0,"crush":0,"out_rate":null}]
```
Необязательные: `sox`, `codec` (по умолчанию `mp3`), `shift`; `r_shift/g_shift/b_shift/crush` и `out_rate` опускаются, если 0/None. Неизвестные ключи сохраняются (`serde(flatten)`).

`settings.json` (`#[serde(default)]`):
```json
{"shortcuts":{"<Action>":{"key":"…","cmd":false,"shift":false,"alt":false}},
 "save_dir":"/Users/<u>/Pictures/glitched","export_png":false,"jpeg_quality":95,"ui_scale":1.0,"lang":"ru|en","theme":"dark|light|system","left_w","right_w","scroll_needs_mod","scope_wave":false,"rand":{…зоны/Custom…},"anim":{…GIF/MP4…}}
```
`ui_scale` ∈ [0.5, 2.0] (Cmd +/=, Cmd −, Cmd 0 — шаг 5%, сброс 100%; Cmd 0 = UI, сброс зума холста по умолчанию Cmd+Shift+0). Сохранение результата: `<save_dir>/glitch_YYYYMMDD_HHMMSS.{jpg|png}` (по умолчанию `~/Pictures/glitched`).
Формат конфигов не менять (аддитивные ключи `settings.json` `rand`/`anim`/`scope_wave` — с `#[serde(default)]`). Единственное расширение: необязательный ключ `layers` в пресете (только если слоёв >1 или слой не по умолчанию): `[{name,visible?,opacity?,mask?{shape:full|rect|bitmap,rect,w,h,rle,invert,feather},…параметры слоя}]`, плоские поля пресета = нижний слой.

## Сборка

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release
cp target/release/mp3glitch ~/Applications/MP3Glitch.app/Contents/MacOS/mp3glitch-gui
codesign --force --sign - ~/Applications/MP3Glitch.app
```
Бандл `~/Applications/MP3Glitch.app` (Info.plist, `Resources/MP3Glitch.icns`, ad-hoc подпись, id `local.mp3glitch.gui`).

## Правила работы

- Не запускать тесты, бенчмарки, дампы картинок и скриншоты экрана без явного запроса.
- Рефакторинг не меняет логику, внешний вид, горячие клавиши и формат конфигов.
- После изменений: собрать release, обновить `.app`, завершить работу.
