use image::{ImageFormat, ImageReader, Limits};
use std::io::Cursor;
use tokio::sync::Semaphore;

static SLOTS: Semaphore = Semaphore::const_new(2);

fn decode(bytes: &[u8]) -> Option<image::DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}

fn resize(image: &image::DynamicImage) -> Option<Vec<u8>> {
    let thumb = if image.width() > 320 || image.height() > 320 {
        image.thumbnail(320, 320)
    } else {
        image.clone()
    };
    let mut png = Cursor::new(Vec::new());
    thumb.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

pub struct Upload {
    pub width: u32,
    pub height: u32,
    pub optimized: u32,
    pub bytes: Vec<u8>,
    pub thumb: Vec<u8>,
    pub webp: Vec<(u32, Vec<u8>)>,
}
pub async fn prepare(bytes: Vec<u8>) -> Option<Upload> {
    let slot = SLOTS.acquire().await.ok()?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let image = decode(&bytes)?;
        let thumb = resize(&image)?;
        let mut webp = Vec::new();
        let mut optimized = 0;
        if !matches!(
            image::guess_format(&bytes),
            Ok(ImageFormat::Gif | ImageFormat::WebP)
        ) {
            for width in [480, 960, 1440] {
                let target = image.width().min(width);
                let scaled = image.thumbnail(target, image.height().min(1920));
                if webp.last().is_none_or(|(w, _)| *w != scaled.width()) {
                    let mut out = Cursor::new(Vec::new());
                    scaled.write_to(&mut out, ImageFormat::WebP).ok()?;
                    if scaled.width() == image.width()
                        && scaled.height() == image.height()
                        && out.get_ref().len() < bytes.len()
                    {
                        optimized = scaled.width();
                    }
                    webp.push((scaled.width(), out.into_inner()));
                }
                if target == image.width() {
                    break;
                }
            }
        }
        Some(Upload {
            width: image.width(),
            height: image.height(),
            optimized,
            bytes,
            thumb,
            webp,
        })
    })
    .await
    .ok()?
}

fn crop(image: &image::DynamicImage, x: u32, y: u32, w: u32, h: u32) -> Option<Vec<u8>> {
    let (width, height) = (image.width(), image.height());
    let cw = width.min((height * w / h).max(1));
    let ch = height.min((width * h / w).max(1));
    let left = (width * x / 100).saturating_sub(cw / 2).min(width - cw);
    let top = (height * y / 100).saturating_sub(ch / 2).min(height - ch);
    let mut result = image.crop_imm(left, top, cw, ch);
    if cw > w || ch > h {
        result = result.thumbnail_exact(w, h)
    }
    let mut png = Cursor::new(Vec::new());
    result.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

pub struct Crops {
    pub square: Vec<u8>,
    pub wide: Vec<u8>,
    pub custom: Vec<(String, Vec<u8>)>,
}
pub async fn variants(
    bytes: Vec<u8>,
    x: u32,
    y: u32,
    presets: std::collections::BTreeMap<String, [u32; 2]>,
) -> Option<Crops> {
    if x > 100 || y > 100 {
        return None;
    }
    let slot = SLOTS.acquire().await.ok()?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let image = decode(&bytes)?;
        let mut custom = Vec::new();
        for (name, [w, h]) in presets {
            custom.push((name, crop(&image, x, y, w, h)?))
        }
        Some(Crops {
            square: crop(&image, x, y, 256, 256)?,
            wide: crop(&image, x, y, 960, 540)?,
            custom,
        })
    })
    .await
    .ok()?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn webp_widths_match_pixels() {
        let mut raw = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(1100, 220)
            .write_to(&mut raw, ImageFormat::Png)
            .unwrap();
        let result = prepare(raw.into_inner()).await.unwrap();
        assert_eq!(result.webp.len(), 3);
        for ((w, bytes), expected) in result.webp.iter().zip([480, 960, 1100]) {
            assert_eq!(*w, expected);
            assert_eq!(image::load_from_memory(bytes).unwrap().width(), expected);
        }
    }

    #[test]
    fn focus_tracks_edges() {
        let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(800, 400, |x, _| {
            image::Rgb([if x < 400 { 0 } else { 255 }, 0, 0])
        }));
        for (x, expected) in [(0, 0), (100, 255)] {
            let bytes = crop(&image, x, 50, 256, 256).unwrap();
            let square = image::load_from_memory(&bytes).unwrap().to_rgb8();
            assert_eq!(square.dimensions(), (256, 256));
            assert_eq!(square.get_pixel(128, 128)[0], expected);
        }
    }
    #[test]
    fn fit_without_upscaling() {
        for (w, h, expected) in [(640, 320, (320, 160)), (8, 16, (8, 16))] {
            let mut raw = Cursor::new(Vec::new());
            image::DynamicImage::new_rgba8(w, h)
                .write_to(&mut raw, ImageFormat::Png)
                .unwrap();
            let thumb = resize(&decode(raw.get_ref()).unwrap()).unwrap();
            let decoded = image::load_from_memory(&thumb).unwrap();
            assert_eq!((decoded.width(), decoded.height()), expected);
        }
        assert!(decode(b"GIF89a").is_none());
    }
}
