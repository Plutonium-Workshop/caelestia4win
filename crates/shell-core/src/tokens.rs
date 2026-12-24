use crate::config::{AppearanceConfig, Config};

/// Computed design tokens. Base values match Caelestia's
/// `plugin/src/Caelestia/Config/tokens.hpp`; appearance scales multiply them.
#[derive(Clone, Debug)]
pub struct Tokens {
    // Rounding
    pub r_xs: f32,
    pub r_sm: f32,
    pub r_md: f32,
    pub r_lg: f32,
    pub r_lg_inc: f32,
    pub r_xl: f32,
    pub r_xl_inc: f32,
    pub r_xxl: f32,
    pub r_full: f32,

    // Spacing / padding
    pub s_xs: f32,
    pub s_sm: f32,
    pub s_md: f32,
    pub s_lg: f32,
    pub s_lg_inc: f32,
    pub s_xl: f32,
    pub s_xl_inc: f32,
    pub s_xxl: f32,

    // Font sizes
    pub f_small: f32,
    pub f_smaller: f32,
    pub f_normal: f32,
    pub f_larger: f32,
    pub f_large: f32,
    pub f_xl: f32,

    // Durations (ms)
    pub d_small: u64,
    pub d_normal: u64,
    pub d_large: u64,
    pub d_xl: u64,
    pub d_fast_spatial: u64,
    pub d_default_spatial: u64,
    pub d_slow_spatial: u64,
    pub d_fast_effects: u64,
    pub d_default_effects: u64,
    pub d_slow_effects: u64,

    /// Component sizes from Caelestia's size tokens.
    pub bar_inner_width: f32,
    pub bar_width: f32,
    pub launcher_item_width: f32,
    pub launcher_item_height: f32,
    pub wallpaper_card_width: f32,
    pub wallpaper_card_height: f32,
    pub notif_width: f32,
    pub osd_slider_width: f32,
    pub osd_slider_height: f32,
    pub session_button: f32,
    pub sidebar_width: f32,

    pub font_family: String,
    pub mono_family: String,
    pub animations: bool,
    pub reduced_motion: bool,
}

impl Default for Tokens {
    fn default() -> Self {
        Self::from_appearance(&AppearanceConfig::default())
    }
}

impl Tokens {
    pub fn from_config(config: &Config) -> Self {
        Self::from_appearance(&config.appearance)
    }

    pub fn from_appearance(a: &AppearanceConfig) -> Self {
        let rs = a.rounding_scale.clamp(0.5, 1.6);
        let ss = a.spacing_scale.clamp(0.75, 1.4);
        let fs = a.font_scale.clamp(0.8, 1.4);
        let animated = a.animations && !a.reduced_motion;
        let ds = if animated { a.animation_scale.clamp(0.25, 2.0) } else { 0.0 };
        let dur = |base: u64| ((base as f32 * ds).round() as u64).min(4000);
        let mono = if a.font_family.eq_ignore_ascii_case("Consolas") || a.font_family.eq_ignore_ascii_case("Cascadia Mono") {
            a.font_family.clone()
        } else {
            "Cascadia Mono".to_string()
        };
        Self {
            r_xs: 4.0 * rs,
            r_sm: 8.0 * rs,
            r_md: 12.0 * rs,
            r_lg: 16.0 * rs,
            r_lg_inc: 20.0 * rs,
            r_xl: 28.0 * rs,
            r_xl_inc: 32.0 * rs,
            r_xxl: 48.0 * rs,
            r_full: 9999.0,
            s_xs: 4.0 * ss,
            s_sm: 8.0 * ss,
            s_md: 12.0 * ss,
            s_lg: 16.0 * ss,
            s_lg_inc: 20.0 * ss,
            s_xl: 28.0 * ss,
            s_xl_inc: 32.0 * ss,
            s_xxl: 48.0 * ss,
            f_small: 11.0 * fs,
            f_smaller: 12.0 * fs,
            f_normal: 13.0 * fs,
            f_larger: 15.0 * fs,
            f_large: 18.0 * fs,
            f_xl: 28.0 * fs,
            d_small: dur(200),
            d_normal: dur(400),
            d_large: dur(600),
            d_xl: dur(1000),
            d_fast_spatial: dur(350),
            d_default_spatial: dur(500),
            d_slow_spatial: dur(650),
            d_fast_effects: dur(150),
            d_default_effects: dur(200),
            d_slow_effects: dur(300),
            bar_inner_width: 40.0,
            bar_width: 58.0,
            launcher_item_width: 600.0,
            launcher_item_height: 57.0,
            wallpaper_card_width: 190.0,
            wallpaper_card_height: 124.0,
            notif_width: 430.0,
            osd_slider_width: 30.0,
            osd_slider_height: 150.0,
            session_button: 80.0,
            sidebar_width: 430.0,
            font_family: a.font_family.clone(),
            mono_family: mono,
            animations: a.animations,
            reduced_motion: a.reduced_motion,
        }
    }
}
