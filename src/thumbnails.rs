use image::{ImageFormat, ImageReader, Limits};
use std::io::Cursor;
use tokio::sync::Semaphore;

static SLOTS: Semaphore = Semaphore::const_new(2);

fn resize(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let thumb = if image.width() > 320 || image.height() > 320 {
        image.thumbnail(320, 320)
    } else {
        image
    };
    let mut png = Cursor::new(Vec::new());
    thumb.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

pub async fn prepare(bytes: Vec<u8>) -> Option<(Vec<u8>, Vec<u8>)> {
    let slot = SLOTS.acquire().await.ok()?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        Some((resize(&bytes)?, bytes))
    })
    .await
    .ok()?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_without_upscaling() {
        for (w, h, expected) in [(640, 320, (320, 160)), (8, 16, (8, 16))] {
            let mut raw = Cursor::new(Vec::new());
            image::DynamicImage::new_rgba8(w, h)
                .write_to(&mut raw, ImageFormat::Png)
                .unwrap();
            let thumb = resize(raw.get_ref()).unwrap();
            let decoded = image::load_from_memory(&thumb).unwrap();
            assert_eq!((decoded.width(), decoded.height()), expected);
        }
        assert!(resize(b"GIF89a").is_none());
    }
}
