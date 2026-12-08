use crate::*;


pub struct Rgb {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

pub struct Source {
    pub id: u64,
    pub full: Arc<Rgb>,
}

pub fn even_crop(img: image::RgbImage) -> image::RgbImage {
    let (w, h) = (img.width() & !1, img.height() & !1);
    if (w, h) == img.dimensions() {
        img
    } else {
        image::imageops::crop_imm(&img, 0, 0, w.max(2), h.max(2)).to_image()
    }
}

pub fn make_source(id: u64, img: image::RgbImage) -> Source {
    let mut img = img;
    let long = img.width().max(img.height());
    if long > MAX_TEX {
        let k = MAX_TEX as f32 / long as f32;
        img = image::imageops::resize(
            &img,
            ((img.width() as f32 * k) as u32).max(2),
            ((img.height() as f32 * k) as u32).max(2),
            image::imageops::FilterType::Triangle,
        );
    }
    let img = even_crop(img);
    let (w, h) = img.dimensions();
    Source { id, full: Arc::new(Rgb { w, h, data: img.into_raw() }) }
}

pub fn load_source(id: u64, path: &Path, tools: &Tools) -> Result<Source, String> {
    let mut c = tools.ffmpeg()?;
    c.arg("-i").arg(path).args(["-frames:v", "1", "-compression_level", "1", "-f", "image2pipe", "-c:v", "png", "pipe:1"]);
    let png = pipe(c, &[], "чтение изображения")?;
    let img = image::load_from_memory(&png).map_err(|e| format!("декодирование: {e}"))?.to_rgb8();
    Ok(make_source(id, img))
}

// ───────────────────────────── parameters ─────────────────────────────
