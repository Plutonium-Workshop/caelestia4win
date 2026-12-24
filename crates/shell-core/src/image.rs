use std::path::Path;

/// Decoded RGBA8 image. Row-major, top-left origin, straight alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl ImageData {
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self { width, height, pixels }
    }

    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        if pixels.len() == (width as usize) * (height as usize) * 4 {
            Some(Self { width, height, pixels })
        } else {
            None
        }
    }

    pub fn solid(width: u32, height: u32, rgba: [u8; 4]) -> Self {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            pixels.extend_from_slice(&rgba);
        }
        Self { width, height, pixels }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let x = x.min(self.width.saturating_sub(1));
        let y = y.min(self.height.saturating_sub(1));
        let i = ((y * self.width + x) * 4) as usize;
        if i + 3 < self.pixels.len() {
            [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]]
        } else {
            [0, 0, 0, 0]
        }
    }

    /// Decodes PNG/JPEG/WebP/BMP bytes and optionally bounds the largest side.
    pub fn decode(bytes: &[u8], max_dim: Option<u32>) -> Result<Self, String> {
        let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8();
        let (w, h) = img.dimensions();
        if let Some(max) = max_dim {
            if w.max(h) > max {
                let scale = max as f32 / w.max(h) as f32;
                let nw = ((w as f32 * scale).round() as u32).max(1);
                let nh = ((h as f32 * scale).round() as u32).max(1);
                let resized = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
                return Ok(Self { width: nw, height: nh, pixels: resized.into_raw() });
            }
        }
        Ok(Self { width: w, height: h, pixels: img.into_raw() })
    }

    pub fn load(path: &Path, max_dim: Option<u32>) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::decode(&bytes, max_dim)
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, String> {
        use image::ImageEncoder;
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&self.pixels, self.width, self.height, image::ExtendedColorType::Rgba8)
            .map_err(|e| e.to_string())?;
        Ok(out)
    }

    /// Fast area average for thumbnails and wallpaper boxes.
    pub fn resize(&self, nw: u32, nh: u32) -> ImageData {
        let nw = nw.max(1);
        let nh = nh.max(1);
        if self.width == 0 || self.height == 0 {
            return ImageData::solid(nw, nh, [0, 0, 0, 255]);
        }
        let mut out = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            let sy0 = (y as u64 * self.height as u64 / nh as u64) as u32;
            let sy1 = (((y as u64 + 1) * self.height as u64 / nh as u64) as u32).max(sy0 + 1).min(self.height);
            for x in 0..nw {
                let sx0 = (x as u64 * self.width as u64 / nw as u64) as u32;
                let sx1 = (((x as u64 + 1) * self.width as u64 / nw as u64) as u32).max(sx0 + 1).min(self.width);
                let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let i = ((sy * self.width + sx) * 4) as usize;
                        r += self.pixels[i] as u64;
                        g += self.pixels[i + 1] as u64;
                        b += self.pixels[i + 2] as u64;
                        a += self.pixels[i + 3] as u64;
                        n += 1;
                    }
                }
                let n = n.max(1);
                let o = ((y * nw + x) * 4) as usize;
                out[o] = (r / n) as u8;
                out[o + 1] = (g / n) as u8;
                out[o + 2] = (b / n) as u8;
                out[o + 3] = (a / n) as u8;
            }
        }
        ImageData { width: nw, height: nh, pixels: out }
    }
}
