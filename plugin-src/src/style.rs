use std::sync::atomic::{AtomicBool, Ordering};

static CONFIG_READY: AtomicBool = AtomicBool::new(false);

pub fn mark_config_ready() {
    CONFIG_READY.store(true, Ordering::Release);
}

pub fn is_config_ready() -> bool {
    CONFIG_READY.load(Ordering::Acquire)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
            a: 255,
        }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn to_d2d(self) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
        windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
            r: self.r as f32 / 255.0,
            g: self.g as f32 / 255.0,
            b: self.b as f32 / 255.0,
            a: self.a as f32 / 255.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FontSpec {
    pub family: String,
    pub size: f32,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub panel_bg: Rgba,
    pub header_bg: Rgba,
    pub window_border: Rgba,
    pub grouping_sep: Rgba,
    pub button_body: Rgba,
    pub border: Rgba,
    pub track_bg: Rgba,
    pub track_border: Rgba,
    pub thumb_body: Rgba,
    pub slider_cursor: Rgba,
    pub text: Rgba,
    pub text_disable: Rgba,
    pub accent: Rgba,
    pub chevron: Rgba,
    pub spin_arrow: Rgba,
    pub control_font: FontSpec,
    pub edit_font: FontSpec,
    pub item_header_width: f32,
    pub item_height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Default,
    AviUtl2,
    Custom,
}

impl ThemeMode {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Default,
            1 => Self::AviUtl2,
            2 => Self::Custom,
            _ => Self::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CustomColors {
    pub bg: Option<u32>,
    pub panel: Option<u32>,
    pub border: Option<u32>,
    pub text: Option<u32>,
    pub accent: Option<u32>,
}

impl Theme {
    /// AviUtl2 標準 style.conf の配色
    pub fn default_aviutl2() -> Self {
        Self {
            panel_bg: Rgba::from_hex(0x202020),
            header_bg: Rgba::from_hex(0x2a2a2a),
            window_border: Rgba::from_hex(0x585858),
            grouping_sep: Rgba::from_hex(0x4c4c4c),
            button_body: Rgba::from_hex(0x484848),
            border: Rgba::from_hex(0x909090),
            track_bg: Rgba::from_hex(0x282828),
            track_border: Rgba::from_hex(0x606060),
            thumb_body: Rgba::from_hex(0x707070),
            slider_cursor: Rgba::from_hex(0xb88070),
            text: Rgba::from_hex(0xffffff),
            text_disable: Rgba::from_hex(0x909090),
            accent: Rgba::from_hex(0x8080e0),
            chevron: Rgba::from_hex(0x3a3a3a),
            spin_arrow: Rgba::from_hex(0x454545),
            control_font: FontSpec {
                family: "Yu Gothic UI".to_string(),
                size: 13.0,
            },
            edit_font: FontSpec {
                family: "Consolas".to_string(),
                size: 13.0,
            },
            item_header_width: 96.0,
            item_height: 24.0,
        }
    }

    pub fn resolve(mode: ThemeMode, bg_alpha: f32, custom: CustomColors) -> Self {
        let mut theme = match mode {
            ThemeMode::Default => Self::default_aviutl2(),
            ThemeMode::AviUtl2 => Self::from_aviutl2_config().unwrap_or_else(Self::default_aviutl2),
            ThemeMode::Custom => {
                let mut t = Self::default_aviutl2();
                if let Some(panel) = custom.panel {
                    t.panel_bg = Rgba::from_hex(panel);
                    if is_light(t.panel_bg) {
                        t.button_body = shift_luma(t.panel_bg, -14);
                        t.thumb_body = shift_luma(t.panel_bg, -64);
                    } else {
                        t.button_body = shift_luma(t.panel_bg, 12);
                    }
                }
                if let Some(bg) = custom.bg {
                    t.header_bg = Rgba::from_hex(bg);
                    t.track_bg = if is_light(t.header_bg) {
                        shift_luma(t.header_bg, -16)
                    } else {
                        scale_rgb(t.header_bg, 1.15)
                    };
                }
                if let Some(border) = custom.border {
                    t.border = Rgba::from_hex(border);
                    if is_light(t.panel_bg) {
                        t.track_border = blend(t.border, t.panel_bg, 0.15);
                        t.window_border = blend(t.border, t.text, 0.15);
                        t.grouping_sep = blend(t.border, t.panel_bg, 0.35);
                    } else {
                        t.track_border = scale_rgb(t.border, 0.85);
                        t.window_border = scale_rgb(t.border, 0.72);
                        t.grouping_sep = scale_rgb(t.border, 0.65);
                    }
                }
                if let Some(text) = custom.text {
                    t.text = Rgba::from_hex(text);
                    t.text_disable = blend(t.text, t.panel_bg, 0.50);
                }
                if let Some(accent) = custom.accent {
                    t.accent = Rgba::from_hex(accent);
                    t.slider_cursor = t.accent;
                }
                t.chevron = blend(t.header_bg, t.text, 0.30);
                t.spin_arrow = blend(t.panel_bg, t.text, 0.25);
                t
            }
        };

        let a = (bg_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        theme.panel_bg = theme.panel_bg.with_alpha(a);
        theme.header_bg = theme.header_bg.with_alpha(a);
        theme
    }

    fn from_aviutl2_config() -> Option<Self> {
        if !CONFIG_READY.load(Ordering::Acquire) {
            return None;
        }
        std::panic::catch_unwind(|| {
            let mut theme = Self::default_aviutl2();
            if let Some(c) = cfg_color("Background") {
                theme.panel_bg = c;
                theme.header_bg = shift_luma(c, if is_light(c) { -16 } else { 18 });
            }
            if let Some(c) = cfg_color("TitleHeader") {
                theme.header_bg = c;
            }
            if let Some(c) = cfg_color("WindowBorder") {
                theme.window_border = c;
            }
            if let Some(c) = cfg_color("GroupingSeparator") {
                theme.grouping_sep = c;
            }
            if let Some(c) = cfg_color("ButtonBody") {
                theme.button_body = c;
            }
            if let Some(c) = cfg_color("Border") {
                theme.border = c;
                theme.track_border = if is_light(theme.panel_bg) {
                    blend(c, theme.panel_bg, 0.15)
                } else {
                    scale_rgb(c, 0.85)
                };
            }
            if let Some(c) = cfg_color("TrackBarRange") {
                theme.track_bg = c;
            }
            if let Some(c) = cfg_color("SliderThumbBody") {
                theme.thumb_body = c;
            }
            if let Some(c) = cfg_color("SliderCursor") {
                theme.slider_cursor = c;
                theme.accent = c;
            }
            if let Some(c) = cfg_color("Text") {
                theme.text = c;
            }
            if let Some(c) = cfg_color("TextDisable") {
                theme.text_disable = c;
            }
            if let Ok(fi) = aviutl2::config::get_font_info("Control")
                && !fi.name.is_empty()
                && fi.size > 0.0
            {
                theme.control_font = FontSpec {
                    family: fi.name,
                    size: fi.size,
                };
            }
            if let Ok(fi) = aviutl2::config::get_font_info("EditControl")
                && !fi.name.is_empty()
                && fi.size > 0.0
            {
                theme.edit_font = FontSpec {
                    family: fi.name,
                    size: fi.size,
                };
            }
            if let Ok(w) = aviutl2::config::get_layout_size("SettingItemHeaderWidth")
                && w >= 48
            {
                theme.item_header_width = w as f32;
            }
            if let Ok(h) = aviutl2::config::get_layout_size("SettingItemHeight")
                && h >= 16
            {
                theme.item_height = (h as f32 + 2.0).clamp(20.0, 40.0);
            }
            theme.chevron = blend(theme.header_bg, theme.text, 0.25);
            theme.spin_arrow = blend(theme.panel_bg, theme.text, 0.22);
            theme
        })
        .ok()
    }
}

fn cfg_color(key: &str) -> Option<Rgba> {
    match aviutl2::config::get_color_code(key) {
        Ok(Some((r, g, b))) => Some(Rgba::rgb(r, g, b)),
        _ => None,
    }
}

fn is_light(c: Rgba) -> bool {
    (c.r as u32 * 299 + c.g as u32 * 587 + c.b as u32 * 114) >= 128_000
}

fn blend(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Rgba {
        r: (a.r as f32 * inv + b.r as f32 * t).round().clamp(0.0, 255.0) as u8,
        g: (a.g as f32 * inv + b.g as f32 * t).round().clamp(0.0, 255.0) as u8,
        b: (a.b as f32 * inv + b.b as f32 * t).round().clamp(0.0, 255.0) as u8,
        a: a.a,
    }
}

fn scale_rgb(c: Rgba, factor: f32) -> Rgba {
    let f = factor.clamp(0.0, 2.0);
    Rgba {
        r: ((c.r as f32 * f).round().clamp(0.0, 255.0)) as u8,
        g: ((c.g as f32 * f).round().clamp(0.0, 255.0)) as u8,
        b: ((c.b as f32 * f).round().clamp(0.0, 255.0)) as u8,
        a: c.a,
    }
}

fn shift_luma(c: Rgba, delta: i16) -> Rgba {
    Rgba {
        r: (c.r as i16 + delta).clamp(0, 255) as u8,
        g: (c.g as i16 + delta).clamp(0, 255) as u8,
        b: (c.b as i16 + delta).clamp(0, 255) as u8,
        a: c.a,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_light_theme_keeps_contrast() {
        let custom = CustomColors {
            bg: Some(0xffffff),
            panel: Some(0xf5f5f5),
            border: Some(0xb0b0b0),
            text: Some(0x202020),
            accent: Some(0x2060e0),
        };
        let t = Theme::resolve(ThemeMode::Custom, 1.0, custom);
        assert_ne!(t.track_bg, t.header_bg);
        assert_ne!(t.button_body, t.panel_bg);
        assert_ne!(t.chevron, t.header_bg);
        assert_ne!(t.spin_arrow, t.panel_bg);
        assert_ne!(t.text_disable, t.text);
        assert!(t.button_body.r < t.panel_bg.r);
        assert!(t.track_bg.r < t.header_bg.r);
    }
}
