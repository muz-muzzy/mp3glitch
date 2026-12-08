[English version](README.en.md)

# MP3Glitch

![MP3Glitch](assets/screenshot.png)

**Реалтайм databending изображений через аудиокодеки.** Картинка превращается в raw-пиксели → моно-аудио (u8) → кодируется в MP3 / Opus / AAC → декодируется → (опционально) проходит цепочку SoX → снова становится картинкой. Артефакты кодека и есть глитч-арт.

## Возможности

- **Кодеки:** MP3, Opus, AAC; настройка bitrate, `pix_fmt`, sample rate и Output Rate (наклон строк).
- **SoX-рэк:** произвольная цепочка эффектов (flanger, phaser и т. д.) поверх декодированного аудио.
- **Реалтайм:** тяжёлый этап (кодек + SoX) кэшируется, сдвиги каналов, Global Shift и Byte Crush считаются в памяти на каждое движение слайдера.
- **Randomize:** режимы Balanced / Analog / Chaos, замки на отдельные параметры, кнопка **Clear** для сброса всех параметров.
- **Undo / Redo:** 100 шагов, включая операции над пресетами.
- **Тачпад:** скролл двумя пальцами над слайдером меняет значение (вверх — больше), `Shift` — ×10/×50, двойной клик — сброс; зум и панорама холста.
- **Пресеты:** сохранение, перезапись, переименование, дубликаты, импорт/экспорт JSON через буфер обмена.
- Вставка и копирование из/в буфер, сохранение в JPG/PNG.

## Установка зависимостей

Нужны `ffmpeg` и `sox` (приложение ищет их в стандартных папках и в `PATH`).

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

## Установка

Скачайте архив для своей платформы со страницы [Releases](../../releases). Сборки на macOS подписаны ad-hoc: при первом запуске откройте приложение через ПКМ → «Открыть».

## Сборка из исходников

```sh
cargo build --release
./target/release/mp3glitch
```
На Linux потребуются dev-пакеты: `libgtk-3-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev` и др. (полный список — в `.github/workflows/release.yml`).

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
