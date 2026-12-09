[English version](README.en.md)

# MP3Glitch

![MP3Glitch](assets/screenshot.png)

https://github.com/user-attachments/assets/f428ef90-5928-4adc-8c9c-2872cac16cba

**Реалтайм databending изображений через аудиокодеки.** Картинка превращается в raw-пиксели → моно-аудио (u8) → кодируется в MP3 / Opus / AAC → декодируется → (опционально) проходит цепочку SoX → снова становится картинкой. Артефакты кодека и есть глитч-арт.

## Возможности

- **Кодеки:** MP3, Opus, AAC; настройка bitrate, `pix_fmt`, sample rate и Output Rate (наклон строк).
- **SoX-рэк:** цепочка эффектов поверх декодированного аудио — echo, phaser, flanger, reverb, overdrive, chorus, tremolo, pitch, compand, allpass, lowpass, highpass, bandreject, sinc, contrast, downsample, upsample (порядок = порядок в цепочке, частоты автоматически ограничиваются по Найквисту).
- **Реалтайм:** тяжёлый этап (кодек + SoX) кэшируется, сдвиги каналов, Global Shift и Byte Crush считаются в памяти на каждое движение слайдера. Работа идёт в полном разрешении.
- **Корректирующие слои и маски:** стопка слоёв с собственными параметрами глитча, видимостью и прозрачностью; каждый слой накладывается поверх нижних. Маска слоя — **Рамка**, **Лассо** или **Кисть**, с **Feather** (растушёвка) и **инверсией**; маску можно двигать мышью. Слои можно добавлять, дублировать, переупорядочивать, скрывать и удалять, копировать/вставлять.
- **Randomize:** режимы Balanced / Analog / Chaos и **Custom** — с настраиваемым меню рандомизации (диапазоны bitrate/rate, шансы и амплитуды сдвигов, Byte Crush, шанс SoX-эффектов); замки на отдельные параметры; случайные зоны масок: количество до 30, диапазон размера зон и выбор формы (Mixed, Rect, Blob, Crack, Dust, Bars, Shards); кнопка **Clear** для сброса.
- **До / После:** сплит-скрин на холсте или удержание `Space` для оригинала.
- **Осциллограмма и RGB-гистограмма** декодированного сигнала.
- **Анимация:** экспорт зацикленных **GIF** и **MP4**; разрешение экспорта — `Оригинал`, `1080p`, `720p`, `480p`; режимы скорости `Fast` (только параметры в памяти, без кодека и SoX) и `Full` (кодек + SoX на каждый кадр); характер движения `Smooth` (синусоида) и `Glitch` (хаотично). Незалоченные параметры и маски колеблются во времени, маски плавно перетекают (Warp / Morph на SDF / Shift). Рендер использует все ядра; на macOS MP4 кодируется через VideoToolbox (при отказе — `libx264`), готовый GIF открывается в Quick Look.
- **Undo / Redo:** 100 шагов, включая операции над пресетами.
- **Тачпад:** скролл двумя пальцами меняет значение слайдера только при зажатом `Option`/`Alt` или `Shift` (чтобы случайная прокрутка панелей не сбивала настройки); `Shift` — ×10/×50, двойной клик — сброс; зум и панорама холста.
- **Пресеты:** сохранение, перезапись, переименование, дубликаты, импорт/экспорт JSON через буфер обмена (слои сохраняются в пресете).
- **Интерфейс:** светлая и тёмная тема, переключатель языка RU / EN, масштаб UI.
- Вставка и копирование из/в буфер, сохранение в JPG/PNG.

## Установка

Готовые сборки **полностью автономны**: `ffmpeg` и `sox` вшиты внутрь, отдельно ставить ничего не нужно. Скачайте файл для своей платформы со страницы [Releases](../../releases).

- **macOS** — `MP3Glitch-macos-apple-silicon.dmg` (M1/M2/M3/M4) или `MP3Glitch-macos-intel.dmg`. Откройте образ и перетащите `MP3Glitch.app` в папку «Программы» (`Applications`). `ffmpeg`, `sox` и их библиотеки лежат внутри `.app`. Сборки подписаны ad-hoc, поэтому при первом запуске macOS может отказаться открыть приложение: нажмите ПКМ → «Открыть» → «Открыть» либо снимите карантин в Терминале:
  ```sh
  xattr -cr /Applications/MP3Glitch.app
  ```
- **Windows** — распакуйте `MP3Glitch-windows-x64.zip`, запустите `mp3glitch.exe`. Это один файл: его можно положить куда угодно. При первом запуске инструменты распаковываются в `%LOCALAPPDATA%\mp3glitch\bin\<версия>\`.
- **Linux** — распакуйте `MP3Glitch-linux-x64.tar.gz`, запустите `./mp3glitch`. Один файл; инструменты распаковываются в `~/.cache/mp3glitch/bin/<версия>/`.

Вшитые `ffmpeg` (GPL-сборка) и `sox` — сторонние программы со своими лицензиями, см. [THIRD_PARTY.md](THIRD_PARTY.md).

## Сборка из исходников

```sh
cargo build --release
./target/release/mp3glitch
```
На Linux потребуются dev-пакеты: `libgtk-3-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev` и др. (полный список — в `.github/workflows/release.yml`).

Сборка без feature `bundle-tools` (по умолчанию) использует системные `ffmpeg` и `sox`: сначала ищет рядом с исполняемым файлом, затем в стандартных папках и `PATH`. Сборка с `--features bundle-tools` вшивает архив `bundled_tools/tools.zip` (`ffmpeg` + `sox`) в бинарник.

### Установка ffmpeg и sox для обычной сборки

**macOS** (Homebrew):
```sh
brew install ffmpeg sox
```

**Windows** (winget или Chocolatey):
```powershell
winget install Gyan.FFmpeg
winget install ChrisBagwell.SoX
# или: choco install ffmpeg sox.portable
```
Убедитесь, что `ffmpeg.exe` и `sox.exe` доступны в `PATH`.

**Linux:**
```sh
sudo apt install ffmpeg sox libsox-fmt-all      # Debian / Ubuntu
sudo dnf install ffmpeg sox                     # Fedora (ffmpeg из RPM Fusion)
sudo pacman -S ffmpeg sox                       # Arch
```

## Горячие клавиши

(на Windows/Linux `Cmd` = `Ctrl`; все сочетания настраиваются в окне настроек)

| Действие | Клавиши |
|---|---|
| Randomize | `Cmd+R` |
| Undo / Redo | `Cmd+Z` / `Cmd+Shift+Z` |
| Копировать результат | `Cmd+C` |
| Сохранить файл | `Cmd+S` |
| Показать оригинал | `Space` (удерживать) |
| Сбросить зум холста | `Cmd+Shift+0` |
| Левая / правая панель | `Cmd+[` / `Cmd+]` |
| UI Scale | `Cmd+=` / `Cmd+-` / `Cmd+0` |

## Конфиги

`~/.config/mp3glitch/presets.json` и `settings.json`. Результаты сохраняются в `~/Pictures/glitched`.
