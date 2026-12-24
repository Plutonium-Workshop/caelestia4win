use serde::{Deserialize, Serialize};

/// Straight-alpha sRGB colour used across the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const BLACK: Color = Color::rgb(0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn from_u32(v: u32) -> Self {
        Self::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a: (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, ..self }
    }
    pub const fn opaque(self) -> Self {
        Self { a: 255, ..self }
    }

    /// Parses `#rgb`, `#rrggbb` or `#rrggbbaa` (also without the `#`).
    pub fn hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        let parse = |h: &str| u8::from_str_radix(h, 16).ok();
        match s.len() {
            3 => Some(Self::rgb(
                parse(&s[0..1])? * 17,
                parse(&s[1..2])? * 17,
                parse(&s[2..3])? * 17,
            )),
            6 => Some(Self::rgb(parse(&s[0..2])?, parse(&s[2..4])?, parse(&s[4..6])?)),
            8 => Some(Self::rgba(
                parse(&s[0..2])?,
                parse(&s[2..4])?,
                parse(&s[4..6])?,
                parse(&s[6..8])?,
            )),
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn to_d2d(self) -> (f32, f32, f32, f32) {
        (
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        )
    }

    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
        Color {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
            a: m(self.a, other.a),
        }
    }

    pub fn lighten(self, amount: f32) -> Color {
        let (h, s, l) = self.to_hsl();
        Color::from_hsl(h, s, l + amount)
    }

    pub fn darken(self, amount: f32) -> Color {
        let (h, s, l) = self.to_hsl();
        Color::from_hsl(h, s, l - amount)
    }

    pub fn luminance(self) -> f32 {
        0.2126 * (self.r as f32 / 255.0) + 0.7152 * (self.g as f32 / 255.0) + 0.0722 * (self.b as f32 / 255.0)
    }

    pub fn hsl_components(self) -> (f32, f32, f32) {
        self.to_hsl()
    }

    pub fn to_hsl(self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) * 0.5;
        if (max - min).abs() < 1e-6 {
            return (0.0, 0.0, l);
        }
        let d = max - min;
        let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        let h = if max == r {
            60.0 * (((g - b) / d) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        ((h + 360.0) % 360.0, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
    }

    /// Hue in degrees, saturation and lightness.
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let h = ((h % 360.0) + 360.0) % 360.0;
        let s = s.clamp(0.0, 1.0);
        let l = l.clamp(0.0, 1.0);
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = l - c * 0.5;
        let (r, g, b) = match h as u32 {
            0..=59 => (c, x, 0.0),
            60..=119 => (x, c, 0.0),
            120..=179 => (0.0, c, x),
            180..=239 => (0.0, x, c),
            240..=299 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Color::rgb(f(r), f(g), f(b))
    }

    pub fn hue_shift(self, degrees: f32) -> Color {
        let (h, s, l) = self.to_hsl();
        Color::from_hsl(h + degrees, s, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let c = Color::hex("#201f23").unwrap();
        assert_eq!(c, Color::rgb(0x20, 0x1f, 0x23));
        assert_eq!(c.to_hex(), "#201f23");
    }

    #[test]
    fn hsl_round_trip_is_stable() {
        let c = Color::rgb(0xc2, 0xc1, 0xff);
        let (h, s, l) = c.to_hsl();
        let d = Color::from_hsl(h, s, l);
        assert!((c.r as i32 - d.r as i32).abs() <= 2);
        assert!((c.g as i32 - d.g as i32).abs() <= 2);
        assert!((c.b as i32 - d.b as i32).abs() <= 2);
    }
}
