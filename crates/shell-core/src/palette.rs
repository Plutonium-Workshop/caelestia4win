use crate::color::Color;
use crate::image::ImageData;
use serde::{Deserialize, Serialize};

/// Material 3 colour roles used by every surface in the shell.
/// Field names mirror Caelestia's `M3Palette` roles.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub inverse_primary: Color,
    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,
    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,
    pub background: Color,
    pub on_background: Color,
    pub surface: Color,
    pub surface_dim: Color,
    pub surface_bright: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub on_surface: Color,
    pub surface_variant: Color,
    pub on_surface_variant: Color,
    pub inverse_surface: Color,
    pub inverse_on_surface: Color,
    pub outline: Color,
    pub outline_variant: Color,
    pub shadow: Color,
    pub scrim: Color,
    pub surface_tint: Color,
    pub success: Color,
    pub on_success: Color,
    pub success_container: Color,
    pub on_success_container: Color,
    pub term: [Color; 16],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorVariant {
    TonalSpot,
    Vibrant,
    Expressive,
    Fidelity,
    Content,
    FruitSalad,
    Rainbow,
}

impl ColorVariant {
    pub const ALL: [ColorVariant; 7] = [
        ColorVariant::TonalSpot,
        ColorVariant::Vibrant,
        ColorVariant::Expressive,
        ColorVariant::Fidelity,
        ColorVariant::Content,
        ColorVariant::FruitSalad,
        ColorVariant::Rainbow,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ColorVariant::TonalSpot => "Tonal Spot",
            ColorVariant::Vibrant => "Vibrant",
            ColorVariant::Expressive => "Expressive",
            ColorVariant::Fidelity => "Fidelity",
            ColorVariant::Content => "Content",
            ColorVariant::FruitSalad => "Fruit Salad",
            ColorVariant::Rainbow => "Rainbow",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            ColorVariant::TonalSpot => "tonal_spot",
            ColorVariant::Vibrant => "vibrant",
            ColorVariant::Expressive => "expressive",
            ColorVariant::Fidelity => "fidelity",
            ColorVariant::Content => "content",
            ColorVariant::FruitSalad => "fruit_salad",
            ColorVariant::Rainbow => "rainbow",
        }
    }
    pub fn from_id(s: &str) -> Self {
        match s {
            "vibrant" => ColorVariant::Vibrant,
            "expressive" => ColorVariant::Expressive,
            "fidelity" => ColorVariant::Fidelity,
            "content" => ColorVariant::Content,
            "fruit_salad" => ColorVariant::FruitSalad,
            "rainbow" => ColorVariant::Rainbow,
            _ => ColorVariant::TonalSpot,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SchemePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub seed: &'static str,
    pub variant: ColorVariant,
}

/// Static schemes shipped with the shell. `caelestia` uses the exact values
/// from `caelestia-dots/caelestia/hypr/scheme/default.lua` in dark mode.
pub const PRESETS: [SchemePreset; 10] = [
    SchemePreset { id: "caelestia", label: "Caelestia", seed: "#7171ac", variant: ColorVariant::TonalSpot },
    SchemePreset { id: "rose_pine", label: "Rosé Pine", seed: "#ebbcba", variant: ColorVariant::Vibrant },
    SchemePreset { id: "catppuccin", label: "Catppuccin Mocha", seed: "#cba6f7", variant: ColorVariant::TonalSpot },
    SchemePreset { id: "tokyo_night", label: "Tokyo Night", seed: "#7aa2f7", variant: ColorVariant::Content },
    SchemePreset { id: "nord", label: "Nord", seed: "#88c0d0", variant: ColorVariant::Content },
    SchemePreset { id: "dracula", label: "Dracula", seed: "#bd93f9", variant: ColorVariant::Vibrant },
    SchemePreset { id: "gruvbox", label: "Gruvbox", seed: "#fabd2f", variant: ColorVariant::Fidelity },
    SchemePreset { id: "everforest", label: "Everforest", seed: "#a7c080", variant: ColorVariant::Content },
    SchemePreset { id: "kanagawa", label: "Kanagawa", seed: "#7e9cd8", variant: ColorVariant::TonalSpot },
    SchemePreset { id: "solarized", label: "Solarized", seed: "#268bd2", variant: ColorVariant::Fidelity },
];

impl Palette {
    /// Exact Caelestia default scheme (`hypr/scheme/default.lua`).
    pub fn caelestia_dark() -> Self {
        let c = |v: u32| Color::from_u32(v);
        Self {
            primary: c(0xc2c1ff),
            on_primary: c(0x2a2a60),
            primary_container: c(0x7171ac),
            on_primary_container: c(0xffffff),
            inverse_primary: c(0x595992),
            secondary: c(0xc6c4e0),
            on_secondary: c(0x2e2e44),
            secondary_container: c(0x45455c),
            on_secondary_container: c(0xb4b2ce),
            tertiary: c(0xf5b2e0),
            on_tertiary: c(0x4e1e44),
            tertiary_container: c(0xbb7da9),
            on_tertiary_container: c(0x000000),
            error: c(0xffb4ab),
            on_error: c(0x690005),
            error_container: c(0x93000a),
            on_error_container: c(0xffdad6),
            background: c(0x131317),
            on_background: c(0xe5e1e7),
            surface: c(0x131317),
            surface_dim: c(0x131317),
            surface_bright: c(0x39393d),
            surface_container_lowest: c(0x0e0e12),
            surface_container_low: c(0x1c1b1f),
            surface_container: c(0x201f23),
            surface_container_high: c(0x2a292e),
            surface_container_highest: c(0x353438),
            on_surface: c(0xe5e1e7),
            surface_variant: c(0x47464f),
            on_surface_variant: c(0xc8c5d1),
            inverse_surface: c(0xe5e1e7),
            inverse_on_surface: c(0x313034),
            outline: c(0x918f9a),
            outline_variant: c(0x47464f),
            shadow: c(0x000000),
            scrim: c(0x000000),
            surface_tint: c(0xc2c1ff),
            success: c(0xb5ccba),
            on_success: c(0x213528),
            success_container: c(0x374b3e),
            on_success_container: c(0xd1e9d6),
            term: [
                c(0x353434), c(0xac73ff), c(0x44def5), c(0xffdcf2),
                c(0x99aad8), c(0xb49fea), c(0x9dceff), c(0xe8d3de),
                c(0xac9fa9), c(0xc093ff), c(0x89ecff), c(0xfff0f6),
                c(0xb5c1dd), c(0xc9b5f4), c(0xbae0ff), c(0xffffff),
            ],
        }
    }

    pub fn caelestia_light() -> Self {
        Self::from_seed(Color::from_u32(0x7171ac), false, ColorVariant::TonalSpot)
    }

    pub fn from_seed(seed: Color, dark: bool, variant: ColorVariant) -> Self {
        let (h0, s0, _) = seed.to_hsl();
        let s0 = s0.max(0.22);
        let (ph, ps, sh, ss, th, ts, neutral_s) = match variant {
            ColorVariant::TonalSpot => (h0, (s0 * 0.85 + 0.25).min(0.75), h0 + 8.0, 0.22, h0 + 58.0, 0.42, 0.10),
            ColorVariant::Vibrant => (h0, (s0 + 0.35).min(0.95), h0 + 14.0, 0.36, h0 + 65.0, 0.62, 0.12),
            ColorVariant::Expressive => (h0 - 28.0, 0.66, h0 + 28.0, 0.34, h0 + 88.0, 0.58, 0.11),
            ColorVariant::Fidelity => (h0, (s0 * 0.9 + 0.1).min(0.8), h0 + 4.0, s0 * 0.35, h0 + 34.0, s0 * 0.55, 0.09),
            ColorVariant::Content => (h0, (s0 * 0.8 + 0.15).min(0.7), h0 + 10.0, 0.18, h0 + 46.0, 0.34, 0.07),
            ColorVariant::FruitSalad => (h0 + 22.0, 0.72, h0 + 150.0, 0.40, h0 - 55.0, 0.60, 0.12),
            ColorVariant::Rainbow => (h0, 0.70, h0 + 75.0, 0.48, h0 + 155.0, 0.62, 0.10),
        };
        let hsl = Color::from_hsl;
        let n_s = neutral_s;
        if dark {
            let primary = hsl(ph, (ps * 0.85).min(0.9), 0.80);
            let on_primary = hsl(ph, (ps * 0.75).min(0.8), 0.22);
            let primary_container = hsl(ph, (ps * 0.68).min(0.78), 0.47);
            let on_primary_container = hsl(ph, 0.25, 0.97);
            let secondary = hsl(sh, ss.min(0.6), 0.82);
            let on_secondary = hsl(sh, ss.min(0.6), 0.23);
            let secondary_container = hsl(sh, (ss * 0.95).min(0.6), 0.35);
            let on_secondary_container = hsl(sh, (ss * 0.6).min(0.5), 0.86);
            let tertiary = hsl(th, ts.min(0.7), 0.83);
            let on_tertiary = hsl(th, ts.min(0.65), 0.23);
            let tertiary_container = hsl(th, (ts * 0.85).min(0.65), 0.55);
            let on_tertiary_container = hsl(th, 0.25, 0.10);
            let surface = hsl(h0, n_s * 0.75, 0.075);
            let mut p = Self {
                primary,
                on_primary,
                primary_container,
                on_primary_container,
                inverse_primary: hsl(ph, ps.min(0.7), 0.45),
                secondary,
                on_secondary,
                secondary_container,
                on_secondary_container,
                tertiary,
                on_tertiary,
                tertiary_container,
                on_tertiary_container,
                error: Color::from_u32(0xffb4ab),
                on_error: Color::from_u32(0x690005),
                error_container: Color::from_u32(0x93000a),
                on_error_container: Color::from_u32(0xffdad6),
                background: surface,
                on_background: hsl(h0, 0.16, 0.92),
                surface,
                surface_dim: hsl(h0, n_s * 0.75, 0.07),
                surface_bright: hsl(h0, n_s * 0.8, 0.24),
                surface_container_lowest: hsl(h0, n_s * 0.7, 0.055),
                surface_container_low: hsl(h0, n_s * 0.75, 0.105),
                surface_container: hsl(h0, n_s * 0.8, 0.125),
                surface_container_high: hsl(h0, n_s * 0.85, 0.16),
                surface_container_highest: hsl(h0, n_s * 0.9, 0.205),
                on_surface: hsl(h0, 0.16, 0.92),
                surface_variant: hsl(h0, n_s * 1.1, 0.31),
                on_surface_variant: hsl(h0, n_s * 1.15, 0.80),
                inverse_surface: hsl(h0, 0.16, 0.92),
                inverse_on_surface: hsl(h0, n_s, 0.20),
                outline: hsl(h0, n_s * 0.75, 0.60),
                outline_variant: hsl(h0, n_s * 0.95, 0.32),
                shadow: Color::BLACK,
                scrim: Color::BLACK,
                surface_tint: primary,
                success: Color::from_u32(0xb5ccba),
                on_success: Color::from_u32(0x213528),
                success_container: Color::from_u32(0x374b3e),
                on_success_container: Color::from_u32(0xd1e9d6),
                term: [Color::BLACK; 16],
            };
            p.term = [
                hsl(h0, n_s, 0.22), hsl(ph, ps.min(0.8), 0.70), hsl(h0 + 160.0, 0.55, 0.72), hsl(th, ts, 0.86),
                hsl(h0 + 220.0, 0.45, 0.75), hsl(h0 + 290.0, 0.50, 0.78), hsl(h0 + 195.0, 0.60, 0.78), hsl(h0, 0.14, 0.86),
                hsl(h0, n_s, 0.62), hsl(ph, ps.min(0.8), 0.78), hsl(h0 + 160.0, 0.60, 0.80), hsl(th, ts, 0.92),
                hsl(h0 + 220.0, 0.50, 0.82), hsl(h0 + 290.0, 0.55, 0.86), hsl(h0 + 195.0, 0.65, 0.86), Color::rgb(0xff, 0xff, 0xff),
            ];
            p
        } else {
            let primary = hsl(ph, (ps * 0.9).min(0.9), 0.38);
            let on_primary = hsl(ph, 0.35, 0.98);
            let primary_container = hsl(ph, (ps * 0.9).min(0.9), 0.88);
            let on_primary_container = hsl(ph, (ps * 0.7).min(0.8), 0.18);
            let secondary = hsl(sh, ss.min(0.55), 0.40);
            let on_secondary = hsl(sh, 0.3, 0.98);
            let secondary_container = hsl(sh, ss.min(0.6), 0.88);
            let on_secondary_container = hsl(sh, ss.min(0.6), 0.19);
            let tertiary = hsl(th, ts.min(0.65), 0.42);
            let on_tertiary = hsl(th, 0.3, 0.98);
            let tertiary_container = hsl(th, ts.min(0.7), 0.88);
            let on_tertiary_container = hsl(th, ts.min(0.65), 0.19);
            let surface = hsl(h0, n_s * 1.3, 0.975);
            let mut p = Self {
                primary,
                on_primary,
                primary_container,
                on_primary_container,
                inverse_primary: hsl(ph, ps.min(0.7), 0.80),
                secondary,
                on_secondary,
                secondary_container,
                on_secondary_container,
                tertiary,
                on_tertiary,
                tertiary_container,
                on_tertiary_container,
                error: Color::from_u32(0xba1a1a),
                on_error: Color::from_u32(0xffffff),
                error_container: Color::from_u32(0xffdad6),
                on_error_container: Color::from_u32(0x410002),
                background: surface,
                on_background: hsl(h0, 0.22, 0.075),
                surface,
                surface_dim: hsl(h0, n_s, 0.87),
                surface_bright: hsl(h0, n_s, 0.985),
                surface_container_lowest: hsl(h0, n_s, 1.0),
                surface_container_low: hsl(h0, n_s * 1.2, 0.955),
                surface_container: hsl(h0, n_s * 1.2, 0.935),
                surface_container_high: hsl(h0, n_s * 1.2, 0.905),
                surface_container_highest: hsl(h0, n_s * 1.2, 0.87),
                on_surface: hsl(h0, 0.22, 0.075),
                surface_variant: hsl(h0, n_s * 1.2, 0.86),
                on_surface_variant: hsl(h0, n_s, 0.32),
                inverse_surface: hsl(h0, n_s * 0.8, 0.19),
                inverse_on_surface: hsl(h0, 0.14, 0.94),
                outline: hsl(h0, n_s * 0.7, 0.50),
                outline_variant: hsl(h0, n_s, 0.78),
                shadow: Color::BLACK,
                scrim: Color::BLACK,
                surface_tint: primary,
                success: Color::from_u32(0x2f6b43),
                on_success: Color::from_u32(0xffffff),
                success_container: Color::from_u32(0xc8f0d0),
                on_success_container: Color::from_u32(0x0b2413),
                term: [Color::BLACK; 16],
            };
            p.term = [
                hsl(h0, n_s, 0.22), hsl(ph, ps.min(0.8), 0.40), hsl(h0 + 160.0, 0.55, 0.34), hsl(th, ts, 0.42),
                hsl(h0 + 220.0, 0.45, 0.42), hsl(h0 + 290.0, 0.50, 0.44), hsl(h0 + 195.0, 0.60, 0.38), hsl(h0, 0.12, 0.80),
                hsl(h0, n_s, 0.44), hsl(ph, ps.min(0.8), 0.48), hsl(h0 + 160.0, 0.60, 0.42), hsl(th, ts, 0.52),
                hsl(h0 + 220.0, 0.50, 0.50), hsl(h0 + 290.0, 0.55, 0.52), hsl(h0 + 195.0, 0.65, 0.46), hsl(h0, 0.15, 0.15),
            ];
            p
        }
    }

    /// Builds the active palette from config values.
    pub fn resolve(scheme: &str, accent: &str, dynamic: bool, seed: Color, dark: bool, variant: ColorVariant) -> Self {
        if dynamic {
            Self::from_seed(seed, dark, variant)
        } else if scheme == "caelestia" {
            if dark {
                Self::caelestia_dark()
            } else {
                Self::caelestia_light()
            }
        } else if let Some(preset) = PRESETS.iter().find(|p| p.id == scheme) {
            let c = Color::hex(preset.seed).unwrap_or(Color::from_u32(0x7171ac));
            Self::from_seed(c, dark, preset.variant)
        } else {
            let c = Color::hex(accent).unwrap_or(Color::from_u32(0x7171ac));
            Self::from_seed(c, dark, variant)
        }
    }

    pub fn lerp(a: &Palette, b: &Palette, t: f32) -> Palette {
        let m = |x: Color, y: Color| x.mix(y, t);
        let mut term = [Color::BLACK; 16];
        for i in 0..16 {
            term[i] = m(a.term[i], b.term[i]);
        }
        Palette {
            primary: m(a.primary, b.primary),
            on_primary: m(a.on_primary, b.on_primary),
            primary_container: m(a.primary_container, b.primary_container),
            on_primary_container: m(a.on_primary_container, b.on_primary_container),
            inverse_primary: m(a.inverse_primary, b.inverse_primary),
            secondary: m(a.secondary, b.secondary),
            on_secondary: m(a.on_secondary, b.on_secondary),
            secondary_container: m(a.secondary_container, b.secondary_container),
            on_secondary_container: m(a.on_secondary_container, b.on_secondary_container),
            tertiary: m(a.tertiary, b.tertiary),
            on_tertiary: m(a.on_tertiary, b.on_tertiary),
            tertiary_container: m(a.tertiary_container, b.tertiary_container),
            on_tertiary_container: m(a.on_tertiary_container, b.on_tertiary_container),
            error: m(a.error, b.error),
            on_error: m(a.on_error, b.on_error),
            error_container: m(a.error_container, b.error_container),
            on_error_container: m(a.on_error_container, b.on_error_container),
            background: m(a.background, b.background),
            on_background: m(a.on_background, b.on_background),
            surface: m(a.surface, b.surface),
            surface_dim: m(a.surface_dim, b.surface_dim),
            surface_bright: m(a.surface_bright, b.surface_bright),
            surface_container_lowest: m(a.surface_container_lowest, b.surface_container_lowest),
            surface_container_low: m(a.surface_container_low, b.surface_container_low),
            surface_container: m(a.surface_container, b.surface_container),
            surface_container_high: m(a.surface_container_high, b.surface_container_high),
            surface_container_highest: m(a.surface_container_highest, b.surface_container_highest),
            on_surface: m(a.on_surface, b.on_surface),
            surface_variant: m(a.surface_variant, b.surface_variant),
            on_surface_variant: m(a.on_surface_variant, b.on_surface_variant),
            inverse_surface: m(a.inverse_surface, b.inverse_surface),
            inverse_on_surface: m(a.inverse_on_surface, b.inverse_on_surface),
            outline: m(a.outline, b.outline),
            outline_variant: m(a.outline_variant, b.outline_variant),
            shadow: m(a.shadow, b.shadow),
            scrim: m(a.scrim, b.scrim),
            surface_tint: m(a.surface_tint, b.surface_tint),
            success: m(a.success, b.success),
            on_success: m(a.on_success, b.on_success),
            success_container: m(a.success_container, b.success_container),
            on_success_container: m(a.on_success_container, b.on_success_container),
            term,
        }
    }

    /// Extracts a vivid seed colour from an image. Pixels are quantised into a
    /// 36-bin hue histogram weighted by saturation and mid-range brightness,
    /// which is fast, deterministic and works well for wallpapers.
    pub fn extract_seed(image: &ImageData) -> Option<Color> {
        if image.width == 0 || image.height == 0 {
            return None;
        }
        let mut bins = [0.0f64; 36];
        let step_x = (image.width / 96).max(1);
        let step_y = (image.height / 96).max(1);
        let mut y = 0;
        while y < image.height {
            let mut x = 0;
            while x < image.width {
                let [r, g, b, _] = image.pixel(x, y);
                let c = Color::rgb(r, g, b);
                let (h, s, l) = c.to_hsl();
                if s > 0.12 && l > 0.12 && l < 0.92 {
                    let weight = (s * 1.4) * (1.0 - (l - 0.5).abs() * 1.5) + 0.05;
                    bins[((h / 10.0) as usize).min(35)] += weight as f64;
                }
                x += step_x;
            }
            y += step_y;
        }
        let (idx, best) = bins
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))?;
        if *best <= 0.0 {
            return None;
        }
        // Weighted hue centre inside a small neighbourhood of the peak.
        let mut hsum = 0.0;
        let mut wsum = 0.0;
        for d in -2i32..=2 {
            let i = (idx as i32 + d).rem_euclid(36) as usize;
            let w = bins[i];
            let hue = (i as f32 + 0.5) * 10.0;
            hsum += hue * w as f32;
            wsum += w as f32;
        }
        let hue = hsum / wsum.max(1e-6);
        Some(Color::from_hsl(hue, 0.62, 0.55))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_default_scheme_matches_upstream() {
        let p = Palette::caelestia_dark();
        assert_eq!(p.surface.to_hex(), "#131317");
        assert_eq!(p.surface_container.to_hex(), "#201f23");
        assert_eq!(p.primary.to_hex(), "#c2c1ff");
        assert_eq!(p.tertiary.to_hex(), "#f5b2e0");
        assert_eq!(p.outline_variant.to_hex(), "#47464f");
    }

    #[test]
    fn generated_schemes_keep_readable_contrast() {
        for variant in ColorVariant::ALL {
            for dark in [true, false] {
                let p = Palette::from_seed(Color::rgb(0x40, 0x90, 0xd0), dark, variant);
                let a = p.on_surface.luminance();
                let b = p.surface.luminance();
                let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                // WCAG AAA for normal text is 7:1.
                assert!(contrast > 7.0, "contrast {contrast} for {variant:?} dark={dark}");
            }
        }
    }
}
