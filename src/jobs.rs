//! File/clipboard writes run in submission order, including undo and redo.
use crate::*;

pub fn atomic_write(path: &Path, json: &str) -> Result<(), String> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("path")?).map_err(|e| e.to_string())?;
    tmp.write_all(json.as_bytes())
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

pub enum WriteResult {
    Message(String),
    Imported(Preset),
}

pub enum WriteJob {
    Import,
    Settings(Settings),
    Presets(Arc<Vec<Preset>>, String),
    Copy(Arc<Rgb>),
    Save(Arc<Rgb>, Settings),
    Json(Preset),
}

impl WriteJob {
    fn run(self) -> Result<WriteResult, String> {
        if let Self::Import = self {
            let text = arboard::Clipboard::new()
                .and_then(|mut c| c.get_text())
                .map_err(|e| trf(Tx::ClipboardErr, &[&e]))?;
            return serde_json::from_str(text.trim())
                .map(WriteResult::Imported)
                .map_err(|e| trf(Tx::PresetNoJson, &[&e]));
        }
        self.write().map(WriteResult::Message)
    }
    fn write(self) -> Result<String, String> {
        match self {
            Self::Import => unreachable!(),
            Self::Settings(s) => s
                .save()
                .map(|_| String::new())
                .map_err(|e| trf(Tx::SettingsSaveErr, &[&e])),
            Self::Presets(p, msg) => write_presets(&p)
                .map(|_| msg)
                .map_err(|e| trf(Tx::PresetsSaveErr, &[&e])),
            Self::Json(p) => {
                let json = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
                arboard::Clipboard::new()
                    .and_then(|mut c| c.set_text(json))
                    .map(|_| tr(Tx::PresetJsonCopied).to_owned())
                    .map_err(|e| trf(Tx::ClipboardErr, &[&e]))
            }
            Self::Copy(r) => {
                let bytes = rgba(&r);
                arboard::Clipboard::new()
                    .and_then(|mut c| {
                        c.set_image(arboard::ImageData {
                            width: r.w as usize,
                            height: r.h as usize,
                            bytes: bytes.into(),
                        })
                    })
                    .map(|_| tr(Tx::Copied).to_owned())
                    .map_err(|e| trf(Tx::ClipboardErr, &[&e]))
            }
            Self::Save(r, s) => {
                let ext = if s.export_png { "png" } else { "jpg" };
                save_unique(&s.save_path(), ext, |path| {
                    let mut file = std::io::BufWriter::new(fs::File::create(path).map_err(|e| e.to_string())?);
                    let color = image::ExtendedColorType::Rgb8;
                    if s.export_png {
                        use image::ImageEncoder;
                        image::codecs::png::PngEncoder::new(&mut file).write_image(&r.data, r.w, r.h, color)
                    } else {
                        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, s.jpeg_quality.clamp(70, 100))
                            .encode(&r.data, r.w, r.h, color)
                    }
                    .map_err(|e| e.to_string())?;
                    file.flush().map_err(|e| e.to_string())
                })
                .map(|path| trf(Tx::Saved, &[&path.display()]))
                .map_err(|e| trf(Tx::SaveFailed, &[&e]))
            }
        }
    }
}

pub fn rgba(img: &Rgb) -> Vec<u8> {
    let mut out = Vec::with_capacity(img.data.len() / 3 * 4);
    for px in img.data.chunks_exact(3) {
        out.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    out
}

pub struct Writes {
    tx: Sender<WriteJob>,
    rx: Receiver<Result<WriteResult, String>>,
    pub pending: usize,
}

impl Writes {
    pub fn new(wake: Wake) -> Self {
        let (tx, jobs) = channel::<WriteJob>();
        let (done, rx) = channel();
        std::thread::spawn(move || {
            for job in jobs {
                if done.send(job.run()).is_err() {
                    break;
                }
                wake();
            }
        });
        Self { tx, rx, pending: 0 }
    }
    pub fn submit(&mut self, job: WriteJob) -> Result<(), String> {
        self.tx.send(job).map_err(|_| tr(Tx::WorkerStopped).to_owned())?;
        self.pending += 1;
        Ok(())
    }
    pub fn poll(&mut self) -> Option<Result<WriteResult, String>> {
        use std::sync::mpsc::TryRecvError;
        match self.rx.try_recv() {
            Ok(msg) => {
                self.pending -= 1;
                Some(msg)
            }
            Err(TryRecvError::Disconnected) if self.pending > 0 => {
                self.pending = 0;
                Some(Err(tr(Tx::WorkerStopped).to_owned()))
            }
            _ => None,
        }
    }
}
