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
    pub grouping_bg: Rgba,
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
    pub control_font: FontSpec,
    pub edit_font: FontSpec,
    pub item_header_width: f32,
    pub item_height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    AviUtl2,
    Dark,
    Default,
    Custom,
}

impl ThemeMode {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::AviUtl2,
            1 => Self::Dark,
            2 => Self::Default,
            3 => Self::Custom,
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
    /// 添付スクリーンショット風のダークテーマ（C:\AviUtl2\data\style.conf 準拠）
    pub fn dark() -> Self {
        Self {
            panel_bg: Rgba::from_hex(0x1b1b1b),
            header_bg: Rgba::from_hex(0x141414),
            window_border: Rgba::from_hex(0x3a3a3a),
            grouping_bg: Rgba::from_hex(0x282828),
            grouping_sep: Rgba::from_hex(0x333333),
            button_body: Rgba::from_hex(0x202020),
            border: Rgba::from_hex(0x555555),
            track_bg: Rgba::from_hex(0x232323),
            track_border: Rgba::from_hex(0x4a4a4a),
            thumb_body: Rgba::from_hex(0x666666),
            slider_cursor: Rgba::from_hex(0xb88070),
            text: Rgba::from_hex(0xffffff),
            text_disable: Rgba::from_hex(0xa0a0a0),
            accent: Rgba::from_hex(0xb88070),
            control_font: FontSpec {
                family: "Yu Gothic UI".to_string(),
                size: 12.5,
            },
            edit_font: FontSpec {
                family: "Consolas".to_string(),
                size: 12.5,
            },
            item_header_width: 96.0,
            item_height: 22.0,
        }
    }

    /// AviUtl2 標準 style.conf の配色
    pub fn default_aviutl2() -> Self {
        Self {
            panel_bg: Rgba::from_hex(0x202020),
            header_bg: Rgba::from_hex(0x2a2a2a),
            window_border: Rgba::from_hex(0x585858),
            grouping_bg: Rgba::from_hex(0x383838),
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
            control_font: FontSpec {
                family: "Yu Gothic UI".to_string(),
                size: 13.0,
            },
            edit_font: FontSpec {
                family: "Consolas".to_string(),
                size: 13.0,
            },
            item_header_width: 96.0,
            item_height: 22.0,
        }
    }

    pub fn resolve(mode: ThemeMode, bg_alpha: f32, custom: CustomColors) -> Self {
        let mut theme = match mode {
            ThemeMode::AviUtl2 => Self::from_aviutl2_config().unwrap_or_else(Self::dark),
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Default => Self::default_aviutl2(),
            ThemeMode::Custom => {
                let mut t = Self::dark();
                if let Some(bg) = custom.bg {
                    t.header_bg = Rgba::from_hex(bg);
                    t.track_bg = darken(t.header_bg, 1.15);
                }
                if let Some(panel) = custom.panel {
                    t.panel_bg = Rgba::from_hex(panel);
                    t.button_body = lighten(t.panel_bg, 8);
                    t.grouping_bg = lighten(t.panel_bg, 14);
                }
                if let Some(border) = custom.border {
                    t.border = Rgba::from_hex(border);
                    t.track_border = darken(t.border, 0.85);
                    t.window_border = darken(t.border, 0.72);
                    t.grouping_sep = darken(t.border, 0.65);
                }
                if let Some(text) = custom.text {
                    t.text = Rgba::from_hex(text);
                    t.text_disable = Rgba::rgb(
                        ((t.text.r as u16 + t.panel_bg.r as u16) / 2) as u8,
                        ((t.text.g as u16 + t.panel_bg.g as u16) / 2) as u8,
                        ((t.text.b as u16 + t.panel_bg.b as u16) / 2) as u8,
                    );
                }
                if let Some(accent) = custom.accent {
                    t.accent = Rgba::from_hex(accent);
                    t.slider_cursor = t.accent;
                }
                t
            }
        };

        let a = (bg_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        theme.panel_bg = theme.panel_bg.with_alpha(a);
        theme.header_bg = theme.header_bg.with_alpha(a);
        theme.grouping_bg = theme.grouping_bg.with_alpha(((a as f32) * 0.92).round() as u8);
        theme
    }

    fn from_aviutl2_config() -> Option<Self> {
        if !CONFIG_READY.load(Ordering::Acquire) {
            return None;
        }
        std::panic::catch_unwind(|| {
            let mut theme = Self::dark();
            if let Some(c) = cfg_color("Background") {
                theme.panel_bg = c;
                theme.header_bg = darken(c, 0.80);
            }
            if let Some(c) = cfg_color("WindowBorder") {
                theme.window_border = c;
            }
            if let Some(c) = cfg_color("Grouping") {
                theme.grouping_bg = c;
            }
            if let Some(c) = cfg_color("GroupingSeparator") {
                theme.grouping_sep = c;
            }
            if let Some(c) = cfg_color("ButtonBody") {
                theme.button_body = c;
            }
            if let Some(c) = cfg_color("Border") {
                theme.border = c;
                theme.track_border = darken(c, 0.85);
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
                theme.item_height = h as f32;
            }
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

fn darken(c: Rgba, factor: f32) -> Rgba {
    let f = factor.clamp(0.0, 2.0);
    Rgba {
        r: ((c.r as f32 * f).round().clamp(0.0, 255.0)) as u8,
        g: ((c.g as f32 * f).round().clamp(0.0, 255.0)) as u8,
        b: ((c.b as f32 * f).round().clamp(0.0, 255.0)) as u8,
        a: c.a,
    }
}

fn lighten(c: Rgba, delta: i16) -> Rgba {
    Rgba {
        r: (c.r as i16 + delta).clamp(0, 255) as u8,
        g: (c.g as i16 + delta).clamp(0, 255) as u8,
        b: (c.b as i16 + delta).clamp(0, 255) as u8,
        a: c.a,
    }
}
