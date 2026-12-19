//! Localization: every user-visible string lives here as `Tx::Key => (ru, en)`.
//! Audio effect names (Echo, Chorus, …) and SoX parameter names are intentionally not translated.

use crate::*;
use std::sync::atomic::AtomicU8;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ru,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 1 { Lang::En } else { Lang::Ru }
}

/// Texts are written with macOS key names; elsewhere `Cmd` is `Ctrl` (the interned replacement is leaked once per string).
fn plat(s: &'static str) -> &'static str {
    if cfg!(target_os = "macos") || !s.contains("Cmd") {
        return s;
    }
    static CACHE: std::sync::Mutex<BTreeMap<usize, &'static str>> = std::sync::Mutex::new(BTreeMap::new());
    let mut m = CACHE.lock().unwrap();
    *m.entry(s.as_ptr() as usize).or_insert_with(|| Box::leak(s.replace("Cmd/Ctrl", "Ctrl").replace("Cmd", "Ctrl").into_boxed_str()))
}

macro_rules! tx {
    ($($k:ident => ($ru:expr, $en:expr)),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Tx { $($k),* }
        pub fn tr(k: Tx) -> &'static str {
            let en = lang() == Lang::En;
            plat(match k { $(Tx::$k => if en { $en } else { $ru }),* })
        }
    };
}

/// Translate and substitute `{0}`, `{1}`… with `args`.
pub fn trf(k: Tx, args: &[&dyn std::fmt::Display]) -> String {
    let mut s = tr(k).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), &a.to_string());
    }
    s
}

tx! {
    // ── app / top bar / status ──
    WorkerStopped => ("Остановился фоновый процесс. Перезапустите приложение.", "Background worker stopped. Restart the app."),
    Search => ("Поиск пресетов", "Search presets"),
    FocusMode => ("Скрыть панели · F6", "Hide panels · F6"),
    Restore => ("Вернуть панели · F6", "Show panels · F6"),
    Saving => ("Сохраняю…", "Saving…"),
    Pending => ("Завершаю запись…", "Finishing writes…"),
    Hint => ("Перетащи картинку в окно, Cmd+V или «Открыть…»", "Drop an image on the window, press Cmd+V, or click “Open…”"),
    NotFound => ("Не найдены: {0} ({1})", "Not found: {0} ({1})"),
    PresetsParseErr => ("presets.json не разобран: {0}", "Could not parse presets.json: {0}"),
    PresetsSaveErr => ("presets.json не сохранён: {0}", "Could not save presets.json: {0}"),
    SettingsSaveErr => ("settings.json не сохранён: {0}", "Could not save settings.json: {0}"),
    SettingsParseErr => ("settings.json не разобран ({0}); сохранён как settings.json.bak", "Could not parse settings.json ({0}); kept as settings.json.bak"),
    Loading => ("Загружаю {0}…", "Loading {0}…"),
    ReadingClipboard => ("Читаю буфер обмена…", "Reading clipboard…"),
    ClipboardName => ("буфер обмена", "clipboard"),
    ClipboardEmpty => ("В буфере обмена нет изображения или файла", "The clipboard has no image or file"),
    StillRendering => ("Результат ещё рендерится — подожди секунду", "Still rendering — wait a second"),
    Copied => ("Скопировано в буфер обмена", "Copied to clipboard"),
    ClipboardErr => ("Буфер обмена: {0}", "Clipboard: {0}"),
    Saved => ("Сохранено: {0}", "Saved: {0}"),
    SaveFailed => ("Не удалось сохранить: {0}", "Could not save: {0}"),
    UiScaleMsg => ("Масштаб интерфейса: {0}%", "UI scale: {0}%"),
    ImageRestored => ("Вернул фото: {0}", "Restored image: {0}"),
    Open => ("Открыть…", "Open…"),
    ImageFilter => ("Изображения", "Images"),
    Paste => ("Вставить", "Paste"),
    UndoTip => ("Отменить ({0})", "Undo ({0})"),
    RedoTip => ("Повторить ({0}, Cmd+Y)", "Redo ({0}, Cmd+Y)"),
    BeforeAfter => ("До/После", "Before/After"),
    CompareTip => ("Сравнение «До / После»: шторка поверх результата", "Before / After comparison: a wipe over the result"),
    WipeVertical => ("Вертикальная шторка (нажми — горизонтальная)", "Vertical wipe (click for horizontal)"),
    WipeHorizontal => ("Горизонтальная шторка (нажми — вертикальная)", "Horizontal wipe (click for vertical)"),
    RightPanelTip => ("Правая панель ({0})", "Right panel ({0})"),
    LeftPanelTip => ("Левая панель ({0})", "Left panel ({0})"),
    SettingsBtn => ("Настройки", "Settings"),
    OriginalHint => ("{0} — оригинал", "{0} — original"),
    FfmpegBanner => ("ffmpeg не найден — без него приложение не работает. Установи: {0}. Затем перезапусти MP3Glitch.", "ffmpeg not found — the app can’t work without it. Install: {0}, then restart MP3Glitch."),
    MsZoom => ("{0} мс · {1}%", "{0} ms · {1}%"),

    // ── canvas ──
    DropHint => ("Перетащи картинку сюда\nCmd+V — вставить, или кнопка «Открыть…»", "Drop an image here\nCmd+V to paste, or use the “Open…” button"),
    Before => ("До", "Before"),
    After => ("После", "After"),
    OriginalBadge => ("ОРИГИНАЛ", "ORIGINAL"),
    RenderingBadge => ("рендер…", "rendering…"),

    // ── left panel ──
    ResetLocks => ("Сбросить замки", "Reset locks"),
    ResetLocksN => ("Сбросить замки ({0})", "Reset locks ({0})"),
    ClearTip => ("Сбросить все параметры (Undo — Cmd+Z)", "Reset all parameters (Undo with Cmd+Z)"),
    CardCodec => ("КОДЕК И ПОТОК", "CODEC & STREAM"),
    CardGeometry => ("ГЕОМЕТРИЯ И БАЙТЫ", "GEOMETRY & BYTES"),
    CardRack => ("SOX РЭК", "SOX RACK"),
    OutRateTip => ("Наклон строк: Input Rate ± 150 Hz. Randomize его не трогает.", "Row tilt: Input Rate ± 150 Hz. Randomize leaves it alone."),
    RackChain => ("Цепочка из пресета (как есть):", "Preset chain (kept as is):"),
    DragFxTip => ("Потяни, чтобы изменить порядок в цепочке", "Drag to reorder the chain"),
    LockedTip => ("Заблокирован: Randomize его не меняет", "Locked: Randomize won’t change it"),
    LockTip => ("Заблокировать от Randomize", "Lock against Randomize"),
    ModeBalanced => ("Balanced", "Balanced"),
    ModeAnalog => ("Analog / Tape", "Analog / Tape"),
    ModeChaos => ("Chaos", "Chaos"),
    HintBalanced => ("Читаемая картинка: мягкая хроматика, Global Shift, умеренный битрейт", "Readable picture: soft chroma, Global Shift, moderate bitrate"),
    HintAnalog => ("Плёночный / ленточный look: gray, yuv420p, gbrp, мягкий битрейт", "Film / tape look: gray, yuv420p, gbrp, gentle bitrate"),
    HintChaos => ("Полный разброс всех параметров", "Everything goes, full parameter spread"),

    // ── right panel / presets ──
    CardPresets => ("ПРЕСЕТЫ", "PRESETS"),
    CardSavePreset => ("СОХРАНИТЬ ПРЕСЕТ", "SAVE PRESET"),
    CardExport => ("ЭКСПОРТ", "EXPORT"),
    NoPresets => ("Нет пресетов в ~/.config/mp3glitch/presets.json", "No presets in ~/.config/mp3glitch/presets.json"),
    PresetMenuHint => ("ПКМ / два пальца — меню пресета. Однослойный пресет применяется к активному слою.", "Right-click / two fingers — preset menu. A one-layer preset applies to the active layer."),
    MenuOverwrite => ("Перезаписать текущими настройками", "Overwrite with current settings"),
    MenuRename => ("Переименовать", "Rename"),
    MenuDuplicate => ("Дублировать", "Duplicate"),
    MenuCopyJson => ("Скопировать JSON пресета", "Copy preset JSON"),
    MenuDelete => ("Удалить", "Delete"),
    PresetOverwritten => ("Пресет «{0}» перезаписан", "Preset “{0}” overwritten"),
    PresetRenamed => ("Переименован: «{0}» → «{1}»", "Renamed: “{0}” → “{1}”"),
    PresetExists => ("Пресет «{0}» уже существует", "Preset “{0}” already exists"),
    PresetCreated => ("Создан пресет «{0}»", "Created preset “{0}”"),
    PresetJsonCopied => ("JSON пресета скопирован", "Preset JSON copied"),
    PresetDeleted => ("Пресет «{0}» удалён (Undo вернёт)", "Preset “{0}” deleted (Undo restores it)"),
    PresetErr => ("Пресет: {0}", "Preset: {0}"),
    PresetNoJson => ("В буфере нет JSON пресета: {0}", "No preset JSON on the clipboard: {0}"),
    PresetNotSaved => ("Пресет не сохранён: {0}", "Preset not saved: {0}"),
    PresetImported => ("Импортирован пресет «{0}»", "Imported preset “{0}”"),
    PresetSaved => ("Пресет «{0}» сохранён", "Preset “{0}” saved"),
    NameHint => ("Название", "Name"),
    SavePreset => ("Сохранить пресет", "Save preset"),
    ImportBtn => ("Импорт из буфера", "Import from clipboard"),
    ImportTip => ("JSON пресета из буфера обмена: сохранить и применить", "Preset JSON from the clipboard: save and apply"),
    CopyBtn => ("Копировать", "Copy"),
    CopyTip => ("В буфер обмена ({0})", "To clipboard ({0})"),
    SaveBtn => ("Сохранить", "Save"),

    // ── settings window ──
    SettingsTitle => ("Настройки", "Settings"),
    Done => ("Готово", "Done"),
    CardShortcuts => ("ГОРЯЧИЕ КЛАВИШИ", "KEYBOARD SHORTCUTS"),
    ShortcutsHelp => ("Кликни по полю и нажми комбинацию. Esc — отмена. Cmd+Y всегда работает как Redo.", "Click a field and press a combination. Esc cancels. Cmd+Y always works as Redo."),
    PressCombo => ("Нажми комбинацию…", "Press a combination…"),
    Reset => ("Сброс", "Reset"),
    ResetDefault => ("Вернуть по умолчанию", "Restore the default"),
    ResetAllShortcuts => ("Сбросить все шорткаты", "Reset all shortcuts"),
    Folder => ("Папка", "Folder"),
    Choose => ("Выбрать…", "Choose…"),
    Format => ("Формат", "Format"),
    JpegQuality => ("Качество JPEG", "JPEG quality"),
    DefaultFolder => ("Папка по умолчанию", "Default folder"),
    CardInterface => ("ИНТЕРФЕЙС", "INTERFACE"),
    UiScaleHelp => ("Cmd +/= — крупнее, Cmd − — мельче, Cmd 0 — 100%", "Cmd +/= — larger, Cmd − — smaller, Cmd 0 — 100%"),
    Language => ("Язык", "Language"),
    LangRu => ("Русский", "Русский"),
    LangEn => ("English", "English"),
    ThemeLabel => ("Тема", "Theme"),
    ThemeDark => ("Тёмная", "Dark"),
    ThemeLight => ("Светлая", "Light"),
    ThemeSystem => ("Системная", "System"),

    // ── shortcut actions ──
    ActRandomize => ("Randomize", "Randomize"),
    ActUndo => ("Отменить (Undo)", "Undo"),
    ActRedo => ("Повторить (Redo)", "Redo"),
    ActCopy => ("Копировать в буфер", "Copy to clipboard"),
    ActSave => ("Сохранить файл", "Save file"),
    ActShowOriginal => ("Показать оригинал (удерживать)", "Show original (hold)"),
    ActResetZoom => ("Сбросить зум", "Reset zoom"),
    ActToggleLeft => ("Левая панель (свернуть/развернуть)", "Left panel (hide/show)"),
    ActToggleRight => ("Правая панель (свернуть/развернуть)", "Right panel (hide/show)"),
    Unbound => ("не задано", "not set"),

    // ── layers & masks ──
    CardLayers => ("СЛОИ", "LAYERS"),
    CardMask => ("ПРОЗРАЧНОСТЬ И МАСКА", "OPACITY & MASK"),
    LayerBase => ("Основа", "Base"),
    LayerWord => ("Слой", "Layer"),
    ZoneWord => ("Зона", "Zone"),
    LayerAdd => ("Добавить слой", "Add layer"),
    LayerAddTip => ("Новый слой над активным (параметры по умолчанию)", "New layer above the active one (default parameters)"),
    LayerDup => ("Дублировать", "Duplicate"),
    LayerDupTip => ("Дублировать активный слой вместе с маской", "Duplicate the active layer with its mask"),
    LayerDel => ("Удалить слой", "Delete layer"),
    LayerDelTip => ("Удалить активный слой (Undo вернёт)", "Delete the active layer (Undo restores it)"),
    LayerUpTip => ("Выше (поверх остальных)", "Move up (blend later)"),
    LayerDownTip => ("Ниже", "Move down"),
    LayerVisTip => ("Показать / скрыть слой", "Show / hide the layer"),
    LayerAutoTip => ("Случайная зона: следующий Randomize с зонами её заменит", "Random zone: the next Randomize with zones replaces it"),
    LayerOpacity => ("Opacity", "Opacity"),
    LayerEditing => ("Параметры слоя: {0}", "Layer settings: {0}"),
    ToolOff => ("Рука", "Pan"),
    ToolOffTip => ("Без выделения: перетаскивание двигает холст (рамка маски двигается и тянется за края в любом режиме)", "No selection: dragging pans the canvas (the mask frame moves and resizes by its edges in any mode)"),
    ToolRect => ("Рамка", "Rect"),
    ToolRectTip => ("Прямоугольник: тяни по картинке; Shift — квадрат; края и углы меняют размер, внутри — перенос", "Rectangle: drag on the picture; Shift for a square; edges and corners resize, inside moves"),
    ToolLasso => ("Лассо", "Lasso"),
    ToolLassoTip => ("Обведи область. Shift — добавить к маске, Alt — вычесть", "Draw around an area. Shift adds to the mask, Alt subtracts"),
    ToolBrush => ("Кисть", "Brush"),
    ToolBrushTip => ("Рисуй маску. Alt — стирать", "Paint the mask. Alt erases"),
    PanHint => ("Двигать холст при активном инструменте: правая/средняя кнопка или Пробел", "Pan with an active tool: right/middle button or Space"),
    BrushSize => ("Размер кисти", "Brush size"),
    MaskInvert => ("Инвертировать", "Invert"),
    MaskShow => ("Показать маску", "Show mask"),
    MaskFeather => ("Feather", "Feather"),
    MaskReset => ("Вся картинка", "Whole picture"),
    MaskResetTip => ("Сбросить маску: слой действует на весь холст", "Reset the mask: the layer covers the whole canvas"),
    MaskState => ("Маска: {0}", "Mask: {0}"),
    MaskFull => ("вся картинка", "whole picture"),
    MaskRectState => ("прямоугольник", "rectangle"),
    MaskPaintState => ("нарисованная", "painted"),
    RandZones => ("Зоны", "Zones"),
    RandZonesTip => ("Randomize добавляет слои со случайными «битыми» зонами (форма и размер — в настройках) (прошлые случайные зоны заменяются)", "Randomize adds layers with random glitch zones (shape and size in the settings) (earlier random zones are replaced)"),
    CopyWord => ("копия", "copy"),
    MenuReplaceAll => ("Заменить все слои", "Replace all layers"),
    MenuInvertMask => ("Инвертировать маску", "Invert mask"),
    MenuClearLayer => ("Очистить слой", "Clear layer"),
    ScrollNeedsMod => ("Прокрутка меняет слайдеры только с Alt / Shift", "Scroll changes sliders only with Alt / Shift"),
    ScrollNeedsModTip => ("Включено: обычный скролл двумя пальцами всегда прокручивает панель. Выключено: скролл над слайдером меняет значение.", "On: plain two-finger scroll always scrolls the panel. Off: scrolling over a slider changes its value."),
    LayersLimit => ("Достигнут лимит слоёв ({0})", "Layer limit reached ({0})"),

    // ── scope / canvas menu / randomize settings / animation ──
    CardScope => ("СКОПЫ", "SCOPE"),
    ScopeRgb => ("RGB", "RGB"),
    ScopeWave => ("Волна", "Wave"),
    ScopeTip => ("RGB-гистограмма результата / осциллограмма искажённого сигнала. Красным — клиппинг (0/255)", "RGB histogram of the result / waveform of the distorted signal. Red = clipping (0/255)"),
    MenuEditFrame => ("Перетащить / изменить рамку", "Move / edit frame"),
    MenuFit => ("Сбросить зум (Fit)", "Reset zoom (Fit)"),
    FitBtn => ("Fit", "Fit"),
    ModeCustom => ("Custom", "Custom"),
    HintCustom => ("Свои диапазоны из настроек (шестерёнка)", "Your own ranges from the settings (gear)"),
    RandSettingsTip => ("Настройки Randomize", "Randomize settings"),
    RandSettingsTitle => ("Настройки Randomize", "Randomize settings"),
    RandZonesOn => ("Случайные слои-зоны", "Random zone layers"),
    RandZoneCount => ("Количество зон", "Zone count"),
    RandZoneShape => ("Форма", "Shape"),
    ShapeRect => ("Прямоугольники", "Rectangles"),
    ShapeMixed => ("Все формы", "Mixed (all shapes)"),
    ShapeBlob => ("Кляксы", "Organic blobs"),
    ShapeCrack => ("Молнии / трещины", "Glitch thunder"),
    ShapeDust => ("Битые пиксели / пыль", "Bit crush / dust"),
    ShapeBars => ("Глитч-полосы", "Scanline bars"),
    ShapeShards => ("Рваные осколки", "Ragged shards"),
    AnimMaskMode => ("Эволюция масок", "Mask evolution mode"),
    MaskModeWarp => ("Warp / дыхание", "Warp / breathe"),
    MaskModeMorph => ("Morph / перетекание", "Morph / flow"),
    MaskModeShift => ("Shift / скачки", "Shift / jump"),
    MaskModeWarpTip => ("Плавное смещение, масштаб и волновое искажение исходной формы", "Smooth drift, scale and wave distortion of the original shape"),
    MaskModeMorphTip => ("Маска перетекает в другую случайную форму (SDF-морфинг) и плавно возвращается — петля бесшовная", "The mask flows into another random shape (SDF morph) and back — seamless loop"),
    MaskModeShiftTip => ("Форма скачками «телепортируется» в новую позицию и размер в такт кадрам", "The shape jumps to a new position and size in beat with the frames"),
    AnimResolution => ("Разрешение", "Resolution"),
    ResOriginal => ("Оригинал", "Original"),
    RandSizeMin => ("Мин. размер зоны", "Min zone size"),
    RandSizeMax => ("Макс. размер зоны", "Max zone size"),
    RandSizeHint => ("Размер — площадь зоны в % от площади холста", "Size is the zone area as % of the canvas area"),
    RandCustomOff => ("Включи режим Custom в выпадающем списке Randomize, чтобы использовать эти диапазоны", "Pick the Custom mode in the Randomize list to use these ranges"),
    RandShiftChance => ("Шанс Global Shift", "Global Shift chance"),
    RandRgbChance => ("Шанс R/G/B Shift", "R/G/B Shift chance"),
    RandFxChance => ("Шанс SoX-эффекта", "SoX effect chance"),
    NoImage => ("Сначала открой изображение", "Open an image first"),
    AnimBtn => ("Анимация GIF / MP4…", "Animation GIF / MP4…"),
    AnimTitle => ("Генератор анимации", "Animation generator"),
    AnimFormat => ("ФОРМАТ", "FORMAT"),
    AnimGifHint => ("Палитра строится через ffmpeg palettegen/paletteuse", "Palette via ffmpeg palettegen/paletteuse"),
    AnimMp4Hint => ("H.264, yuv420p (на macOS аппаратно через VideoToolbox, если доступен)", "H.264, yuv420p (hardware VideoToolbox on macOS when available)"),
    AnimSpeed => ("РЕЖИМ", "MODE"),
    AnimFast => ("Fast (в памяти)", "Fast (in memory)"),
    AnimFastTip => ("Fast: анимируются Global Shift, R/G/B Shift, Byte Crush, Opacity и маски — без кодека и SoX", "Fast: Global Shift, R/G/B Shift, Byte Crush, Opacity and masks move — no codec or SoX"),
    AnimFull => ("Full (кодек + SoX)", "Full (codec + SoX)"),
    AnimFullTip => ("Full: на каждый кадр заново прогоняются кодек и SoX (Bitrate, Rate, Output Rate, эффекты) — заметно медленнее", "Full: codec and SoX re-run for every frame (Bitrate, Rate, Output Rate, effects) — much slower"),
    AnimMotionCard => ("ДВИЖЕНИЕ", "MOTION"),
    AnimFrames => ("Кадров", "Frames"),
    AnimAmp => ("Амплитуда параметров", "Parameter amplitude"),
    AnimMaskPct => ("Эволюция масок", "Mask evolution"),
    AnimMaskHint => ("0% — маски статичны; 10–30% — дыхание и дрейф; 70–100% — сильная деформация. В конце цикла форма возвращается к исходной", "0% — masks stay; 10–30% — breathing and drift; 70–100% — heavy deformation. The shape returns to the original at the loop end"),
    AnimMotion => ("Движение", "Motion"),
    MotionSmooth => ("Smooth / синусоида", "Smooth / sine"),
    MotionGlitch => ("Glitch / хаотично", "Glitch / chaotic"),
    AnimLocksHint => ("Залоченные параметры остаются статичными", "Locked parameters stay static"),
    AnimProgress => ("кадр {0}/{1} · ещё ~{2} с", "frame {0}/{1} · ~{2} s left"),
    AnimCancel => ("Отмена", "Cancel"),
    AnimRender => ("Рендер", "Render"),
    AnimSaved => ("Анимация сохранена: {0}", "Animation saved: {0}"),
    AnimFailed => ("Анимация не удалась: {0}", "Animation failed: {0}"),
    MenuDuplicateSel => ("Дублировать выбранные ({0})", "Duplicate selected ({0})"),
    MenuDeleteSel => ("Удалить выбранные ({0})", "Delete selected ({0})"),
    MenuHideSel => ("Скрыть выбранные", "Hide selected"),
    MenuShowSel => ("Показать выбранные", "Show selected"),
    LayersCopied => ("Скопировано слоёв: {0}", "Layers copied: {0}"),
    LayersPasted => ("Вставлено слоёв: {0}", "Layers pasted: {0}"),
    MenuMoveMask => ("Сдвинуть маску", "Move mask"),
    MoveMaskHint => ("Перетащи мышью по холсту, чтобы сдвинуть маску (или drag с зажатым Cmd/Ctrl)", "Drag on the canvas to move the mask (or drag holding Cmd/Ctrl)"),
    AnimOpenWhenDone => ("Открыть после рендера", "Open when finished"),
    AnimOpen => ("Открыть", "Open"),
    AnimReveal => ("Показать в папке", "Show in folder"),
    AnimDoneInfo => ("Готово: {0} кадров за {1} с", "Done: {0} frames in {1} s"),
    AnimCancelled => ("Рендер анимации отменён", "Animation render cancelled"),

    // ── tools / engine / io errors ──
    HintWindows => ("winget install ffmpeg  (или распакуй ffmpeg в C:\\ffmpeg\\bin); sox — с sourceforge.net/projects/sox", "winget install ffmpeg  (or unpack ffmpeg into C:\\ffmpeg\\bin); sox from sourceforge.net/projects/sox"),
    HintLinux => ("sudo apt install ffmpeg sox  (или dnf/pacman install ffmpeg sox)", "sudo apt install ffmpeg sox  (or dnf/pacman install ffmpeg sox)"),
    ToolMissing => ("{0} не найден ({1})", "{0} not found ({1})"),
    SpawnFailed => ("{0}: не удалось запустить: {1}", "{0}: could not start: {1}"),
    ReadingImage => ("чтение изображения", "reading image"),
    DecodeErr => ("декодирование: {0}", "decoding: {0}"),
    NoHome => ("нет домашней папки", "no home folder"),
    BadFrameSize => ("неожиданный размер кадра: {0} байт", "unexpected frame size: {0} bytes"),
}
