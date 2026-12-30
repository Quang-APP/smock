//! A small offline set of real-world and public-domain visual references.
//! Compressed source bytes are embedded; at most the active step's image is decoded.
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use zune_jpeg::{JpegDecoder, zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions}};
pub struct Reference {
    pub id: &'static str,
    pub title: &'static str,
    pub credit: &'static str,
    pub source: &'static str,
    pub license: &'static str,
    jpeg: &'static [u8],
}
const CUPS: Reference = Reference {
    id: "cups", title: "Mug vs cup", credit: "Vikidim / Wikimedia Commons",
    source: "https://commons.wikimedia.org/wiki/File:Mug_vs_cup.jpg",
    license: "CC0 1.0", jpeg: include_bytes!("references/cups.jpg"),
};
const CORRIDOR: Reference = Reference {
    id: "corridor", title: "Building Corridor", credit: "Paul The Writer / Wikimedia Commons",
    source: "https://commons.wikimedia.org/wiki/File:Building_Corridor.jpg",
    license: "CC0 1.0", jpeg: include_bytes!("references/corridor.jpg"),
};
const STILL: Reference = Reference {
    id: "still-life", title: "Still Life with Teapot and Fruit", credit: "Paul Gauguin, 1896 / The Met",
    source: "https://www.metmuseum.org/art/collection/search/437999",
    license: "Public Domain / Met Open Access", jpeg: include_bytes!("references/still-life.jpg"),
};
const HAND: Reference = Reference {
    id: "palm", title: "Human Palm", credit: "ESEMES / Wikimedia Commons",
    source: "https://commons.wikimedia.org/wiki/File:Human_Palm.jpg",
    license: "CC BY 3.0", jpeg: include_bytes!("references/palm.jpg"),
};
pub fn for_lesson(id: &str) -> Option<&'static Reference> {
    match id {
        "tablet" | "oval" | "measure" | "flat" => Some(&CUPS),
        "onepoint" | "room" => Some(&CORRIDOR),
        "twotone" | "borrow" => Some(&STILL),
        "hands" => Some(&HAND),
        _ => None,
    }
}
fn decode(reference: &Reference) -> Option<ColorImage> {
    let opt = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(reference.jpeg), opt);
    decoder.decode_headers().ok()?;
    let (w, h) = decoder.dimensions()?;
    // Bounded images are baked into the app, not opened as arbitrary external files.
    if w == 0 || h == 0 || w > 640 || h > 640 { return None; }
    let rgb = decoder.decode().ok()?;
    if rgb.len() != w.checked_mul(h)?.checked_mul(3)? { return None; }
    Some(ColorImage::from_rgb([w,h], &rgb))
}
pub fn texture(ctx: &Context, reference: &Reference) -> Option<TextureHandle> {
    Some(ctx.load_texture(reference.id, decode(reference)?, TextureOptions::LINEAR))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn embedded_photos_are_bounded_and_decodable() {
        for r in [&CUPS,&CORRIDOR,&STILL,&HAND] {
            let decoded = decode(r).expect(r.id);
            assert!(decoded.resolution().iter().all(|v| *v > 0 && *v <= 640));
            assert!(r.jpeg.len() < 120_000);
            assert!(r.source.starts_with("https://"));
        }
    }
}
