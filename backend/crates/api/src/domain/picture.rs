//! Yuklangan suratni tayyorlash: turi mazmunidan aniqlanadi, kichraytiriladi va JPEG qilib qayta
//! yoziladi (ichidagi joylashuv va boshqa EXIF ma'lumotlari shu bilan o'chadi).

use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage, codecs::jpeg::JpegEncoder};

#[derive(Debug, PartialEq, Eq)]
pub enum PictureError {
    /// JPG, PNG yoki WEBP emas (yoki buzilgan)
    Format,
    /// Piksel o'lchami chegaradan katta
    Dimensions,
}

const MAX_SIDE: u32 = 8000;

/// Uzun tomoni `max` pikseldan oshmaydigan JPEG qaytaradi
pub fn to_jpeg(bytes: &[u8], max: u32) -> Result<Vec<u8>, PictureError> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| PictureError::Format)?;
    if !matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)) {
        return Err(PictureError::Format);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let failed = |e| match e {
        image::ImageError::Limits(_) => PictureError::Dimensions,
        _ => PictureError::Format,
    };
    let mut decoder = reader.into_decoder().map_err(failed)?;
    let orientation = decoder.orientation().map_err(failed)?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(failed)?;
    img.apply_orientation(orientation);
    if img.width() > max || img.height() > max {
        img = img.resize(max, max, image::imageops::FilterType::Lanczos3);
    }
    // shaffof joylar oq bo'ladi (JPEG shaffoflikni saqlamaydi)
    let rgba = img.to_rgba8();
    let rgb = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let on_white = |c: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8;
        Rgb([on_white(r), on_white(g), on_white(b)])
    });
    let mut out = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut out, 85)).map_err(|_| PictureError::Format)?;
    Ok(out)
}

#[cfg(test)]
pub fn sample_png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(w, h, image::Rgba([0, 128, 0, 0])).write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_and_converts_to_jpeg() {
        let out = to_jpeg(&sample_png(1200, 600), 300).unwrap();
        let img = image::load_from_memory_with_format(&out, ImageFormat::Jpeg).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (300, 150));
        assert!(img.get_pixel(0, 0).0.iter().all(|c| *c > 250), "shaffof joy oq");
    }

    #[test]
    fn rejects_other_content() {
        assert_eq!(to_jpeg(b"<svg onload=alert(1)>", 300), Err(PictureError::Format));
        assert_eq!(to_jpeg(b"GIF89a....", 300), Err(PictureError::Format));
        assert_eq!(to_jpeg(&sample_png(MAX_SIDE + 1, 1), 300), Err(PictureError::Dimensions));
    }
}
