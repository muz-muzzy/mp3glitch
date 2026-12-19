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

pub fn even_crop(mut img: image::RgbImage) -> image::RgbImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return image::RgbImage::from_pixel(2, 2, image::Rgb([0, 0, 0]));
    }
    // A 1-pixel axis cannot be cropped to an even size: duplicate it instead of leaving an odd (or 0) dimension.
    if w == 1 {
        let mut padded = image::RgbImage::new(2, h);
        for y in 0..h {
            let p = *img.get_pixel(0, y);
            padded.put_pixel(0, y, p);
            padded.put_pixel(1, y, p);
        }
        img = padded;
    }
    if img.height() == 1 {
        let w = img.width();
        let mut padded = image::RgbImage::new(w, 2);
        for x in 0..w {
            let p = *img.get_pixel(x, 0);
            padded.put_pixel(x, 0, p);
            padded.put_pixel(x, 1, p);
        }
        img = padded;
    }
    let (w, h) = img.dimensions();
    let (ew, eh) = (w & !1, h & !1);
    if (ew, eh) == (w, h) {
        img
    } else {
        image::imageops::crop_imm(&img, 0, 0, ew, eh).to_image()
    }
}

pub fn make_source(id: u64, img: image::RgbImage) -> Source {
    let mut img = img;
    let long = img.width().max(img.height());
    if long > MAX_TEX && img.width() > 0 && img.height() > 0 {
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
    let png = pipe(c, &[], tr(Tx::ReadingImage))?;
    let img = image::load_from_memory(&png).map_err(|e| trf(Tx::DecodeErr, &[&e]))?.to_rgb8();
    Ok(make_source(id, img))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dims(img: &image::RgbImage) -> (u32, u32) {
        img.dimensions()
    }

    #[test]
    fn even_crop_keeps_even_bounds_for_tiny_images() {
        let one = image::RgbImage::from_pixel(1, 1, image::Rgb([12, 34, 56]));
        let out = even_crop(one);
        assert_eq!(dims(&out), (2, 2));
        assert!(out.pixels().all(|p| *p == image::Rgb([12, 34, 56])));

        let empty = image::RgbImage::new(0, 0);
        assert_eq!(dims(&even_crop(empty)), (2, 2));

        let narrow = image::RgbImage::from_fn(1, 5, |_, y| image::Rgb([0, y as u8, 0]));
        let out = even_crop(narrow);
        assert_eq!(dims(&out), (2, 4));
        assert_eq!(*out.get_pixel(0, 3), image::Rgb([0, 3, 0]));
        assert_eq!(*out.get_pixel(1, 3), image::Rgb([0, 3, 0]));

        let short = image::RgbImage::from_fn(5, 1, |x, _| image::Rgb([x as u8, 0, 0]));
        let out = even_crop(short);
        assert_eq!(dims(&out), (4, 2));
        assert_eq!(*out.get_pixel(3, 0), image::Rgb([3, 0, 0]));
        assert_eq!(*out.get_pixel(3, 1), image::Rgb([3, 0, 0]));
    }

    #[test]
    fn even_crop_crops_odd_images_without_losing_origin() {
        let img = image::RgbImage::from_fn(3, 5, |x, y| image::Rgb([x as u8, y as u8, 9]));
        let out = even_crop(img);
        assert_eq!(dims(&out), (2, 4));
        assert_eq!(*out.get_pixel(1, 3), image::Rgb([1, 3, 9]));
    }

    #[test]
    fn make_source_normalizes_small_images() {
        let s = make_source(7, image::RgbImage::from_pixel(1, 1, image::Rgb([1, 2, 3])));
        assert_eq!((s.id, s.full.w, s.full.h, s.full.data.len()), (7, 2, 2, 12));
        let s = make_source(8, image::RgbImage::from_pixel(3, 3, image::Rgb([1, 2, 3])));
        assert_eq!((s.full.w, s.full.h), (2, 2));
    }
}

// ───────────────────────────── parameters ─────────────────────────────
