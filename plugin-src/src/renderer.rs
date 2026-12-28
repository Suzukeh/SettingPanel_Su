use anyhow::{Context, Result};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnLoad, WICRect,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{PCWSTR, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::inspector::{EffectCard, ObjectSnapshot, UiRow};
use crate::style::{Rgba, Theme};

const MAX_TEXTURE_DIM: u32 = 4096;
const HEADER_HEIGHT: f32 = 26.0;
const GROUP_HEIGHT: f32 = 20.0;
const SEPARATOR_HEIGHT: f32 = 14.0;
const CARD_BOTTOM_PAD: f32 = 4.0;
const CTRL_PAD_Y: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackDisplayMode {
    AviUtl2,
    CurrentValue,
}

impl TrackDisplayMode {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::CurrentValue,
            _ => Self::AviUtl2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RenderOptions {
    pub panel_width: f32,
    pub ui_scale: f32,
    pub max_height: f32,
    pub scroll_y: f32,
    pub show_header_icons: bool,
    pub track_display: TrackDisplayMode,
    pub theme: Theme,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            panel_width: 360.0,
            ui_scale: 2.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        }
    }
}

pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    /// BGRA8 バッファ（32bpp）
    pub bgra: Vec<u8>,
}

struct Factories {
    wic: IWICImagingFactory,
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
}

thread_local! {
    // プロセス終了 / DLL unload 時に COM ランタイムの破棄順序と競合して
    // 0xc0000005 になるのを避けるため ManuallyDrop で保持する。
    static FACTORIES: std::cell::RefCell<std::mem::ManuallyDrop<Option<Factories>>> =
        const { std::cell::RefCell::new(std::mem::ManuallyDrop::new(None)) };
}

fn with_factories<R>(f: impl FnOnce(&Factories) -> Result<R>) -> Result<R> {
    FACTORIES.with(|cell| {
        if cell.borrow().is_none() {
            let created = unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let wic: IWICImagingFactory =
                    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                        .context("IWICImagingFactory の作成に失敗")?;
                let d2d: ID2D1Factory =
                    D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                        .context("ID2D1Factory の作成に失敗")?;
                let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                    .context("IDWriteFactory の作成に失敗")?;
                Factories { wic, d2d, dwrite }
            };
            *cell.borrow_mut() = std::mem::ManuallyDrop::new(Some(created));
        }
        let borrow = cell.borrow();
        f(borrow.as_ref().expect("factories initialized"))
    })
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn card_height(card: &EffectCard, row_h: f32) -> f32 {
    let mut h = HEADER_HEIGHT;
    if card.rows.is_empty() {
        return h + CARD_BOTTOM_PAD;
    }
    for row in &card.rows {
        h += row_height(row, row_h);
    }
    h + CARD_BOTTOM_PAD
}

fn row_height(row: &UiRow, row_h: f32) -> f32 {
    match row {
        UiRow::GroupHeader { .. } => GROUP_HEIGHT,
        UiRow::Separator { .. } => SEPARATOR_HEIGHT,
        UiRow::Text {
            multiline: true, ..
        } => (row_h * 1.67).round().max(36.0),
        _ => row_h,
    }
}

pub fn render_snapshot(snapshot: &ObjectSnapshot, opts: &RenderOptions) -> Result<RenderedImage> {
    let logical_w = opts.panel_width.clamp(220.0, 1600.0);
    let scale = opts.ui_scale.clamp(0.5, 4.0);
    let row_h = opts.theme.item_height.clamp(18.0, 40.0);

    let mut total_h = 0.0f32;
    for card in &snapshot.cards {
        total_h += card_height(card, row_h);
    }
    if total_h < HEADER_HEIGHT {
        total_h = HEADER_HEIGHT;
    }

    let visible_h = if opts.max_height > 0.0 {
        total_h.min(opts.max_height)
    } else {
        total_h
    };
    let max_scroll = (total_h - visible_h).max(0.0);
    let clamped_scroll_y = opts.scroll_y.clamp(0.0, max_scroll);

    let eff_scale = scale
        .min(MAX_TEXTURE_DIM as f32 / logical_w)
        .min(MAX_TEXTURE_DIM as f32 / visible_h);
    let phys_w = ((logical_w * eff_scale).round().max(1.0) as u32).min(MAX_TEXTURE_DIM);
    let phys_h = ((visible_h * eff_scale).round().max(1.0) as u32).min(MAX_TEXTURE_DIM);
    let render_scale_x = phys_w as f32 / logical_w;
    let render_scale_y = phys_h as f32 / visible_h;

    let bgra = with_factories(|fx| unsafe {
        let bitmap = fx
            .wic
            .CreateBitmap(
                phys_w,
                phys_h,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )
            .context("WICビットマップの作成に失敗")?;

        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt: ID2D1RenderTarget = fx
            .d2d
            .CreateWicBitmapRenderTarget(&bitmap, &rt_props)
            .context("D2Dレンダーターゲットの作成に失敗")?;
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

        let stroke_round = fx
            .d2d
            .CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    ..Default::default()
                },
                None,
            )
            .context("StrokeStyle の作成に失敗")?;

        let theme = &opts.theme;
        let fmt_title = make_text_format(
            &fx.dwrite,
            &theme.control_font.family,
            theme.control_font.size,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let fmt_label_center = make_text_format(
            &fx.dwrite,
            &theme.control_font.family,
            theme.control_font.size - 0.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
        )?;
        let fmt_label_left = make_text_format(
            &fx.dwrite,
            &theme.control_font.family,
            theme.control_font.size - 0.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let fmt_group = make_text_format(
            &fx.dwrite,
            &theme.control_font.family,
            theme.control_font.size - 1.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let fmt_value_center = make_text_format(
            &fx.dwrite,
            &theme.edit_font.family,
            theme.edit_font.size,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
        )?;
        let fmt_value_left = make_text_format(
            &fx.dwrite,
            &theme.control_font.family,
            theme.control_font.size - 0.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let fmt_value_multi = make_text_format(
            &fx.dwrite,
            &theme.control_font.family,
            theme.control_font.size - 1.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let fmt_compact_center = make_text_format(
            &fx.dwrite,
            &theme.edit_font.family,
            (theme.edit_font.size - 1.5).max(9.0),
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
        )?;
        let fmt_compact_left = make_text_format(
            &fx.dwrite,
            &theme.control_font.family,
            (theme.control_font.size - 2.0).max(9.0),
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;

        let painter = Painter {
            fx,
            rt: &rt,
            stroke_round: &stroke_round,
            theme,
            fmt_title,
            fmt_label_center,
            fmt_label_left,
            fmt_group,
            fmt_value_center,
            fmt_value_left,
            fmt_value_multi,
            fmt_compact_center,
            fmt_compact_left,
            logical_w,
            header_w: theme.item_header_width.min((logical_w * 0.34).max(60.0)),
            row_h,
            show_header_icons: opts.show_header_icons,
            track_display: opts.track_display,
        };

        rt.BeginDraw();
        rt.Clear(Some(&Rgba { r: 0, g: 0, b: 0, a: 0 }.to_d2d()));
        rt.SetTransform(&Matrix3x2 {
            M11: render_scale_x,
            M12: 0.0,
            M21: 0.0,
            M22: render_scale_y,
            M31: 0.0,
            M32: -clamped_scroll_y * render_scale_y,
        });

        if snapshot.cards.is_empty() {
            painter.fill_rect(0.0, 0.0, logical_w, total_h, theme.panel_bg)?;
        } else {
            let mut y = 0.0f32;
            for (idx, card) in snapshot.cards.iter().enumerate() {
                let ch = card_height(card, row_h);
                painter.draw_card(card, y, ch, idx > 0)?;
                y += ch;
            }
        }

        painter.stroke_rect(
            0.0,
            clamped_scroll_y,
            logical_w,
            clamped_scroll_y + visible_h,
            theme.window_border,
            1.0,
        )?;

        rt.EndDraw(None, None).context("D2D EndDraw に失敗")?;

        let stride = phys_w * 4;
        let mut buf = vec![0u8; (stride * phys_h) as usize];
        let rc = WICRect {
            X: 0,
            Y: 0,
            Width: phys_w as i32,
            Height: phys_h as i32,
        };
        bitmap
            .CopyPixels(&rc, stride, &mut buf)
            .context("WIC CopyPixels に失敗")?;
        Ok(buf)
    })?;

    Ok(RenderedImage {
        width: phys_w,
        height: phys_h,
        bgra,
    })
}

fn make_text_format(
    dwrite: &IDWriteFactory,
    family: &str,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
    multiline: bool,
) -> Result<IDWriteTextFormat> {
    let family_w = to_wide_null(family);
    let fmt = unsafe {
        dwrite
            .CreateTextFormat(
                PCWSTR(family_w.as_ptr()),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size.max(8.0),
                w!("ja-JP"),
            )
            .or_else(|_| {
                dwrite.CreateTextFormat(
                    w!("Yu Gothic UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size.max(8.0),
                    w!("ja-JP"),
                )
            })
            .context("IDWriteTextFormat の作成に失敗")?
    };
    unsafe {
        let _ = fmt.SetTextAlignment(align);
        let _ = fmt.SetParagraphAlignment(if multiline {
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR
        } else {
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER
        });
        let _ = fmt.SetWordWrapping(if multiline {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        });
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        if let Ok(ellipsis) = dwrite.CreateEllipsisTrimmingSign(&fmt) {
            let _ = fmt.SetTrimming(&trimming, Some(&ellipsis));
        }
    }
    Ok(fmt)
}

struct Painter<'a> {
    fx: &'a Factories,
    rt: &'a ID2D1RenderTarget,
    stroke_round: &'a ID2D1StrokeStyle,
    theme: &'a Theme,
    fmt_title: IDWriteTextFormat,
    fmt_label_center: IDWriteTextFormat,
    fmt_label_left: IDWriteTextFormat,
    fmt_group: IDWriteTextFormat,
    fmt_value_center: IDWriteTextFormat,
    fmt_value_left: IDWriteTextFormat,
    fmt_value_multi: IDWriteTextFormat,
    fmt_compact_center: IDWriteTextFormat,
    fmt_compact_left: IDWriteTextFormat,
    logical_w: f32,
    header_w: f32,
    row_h: f32,
    show_header_icons: bool,
    track_display: TrackDisplayMode,
}

impl<'a> Painter<'a> {
    fn brush(&self, color: Rgba) -> Result<ID2D1SolidColorBrush> {
        unsafe {
            self.rt
                .CreateSolidColorBrush(&color.to_d2d(), None)
                .context("CreateSolidColorBrush に失敗")
        }
    }

    fn fill_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgba) -> Result<()> {
        let b = self.brush(color)?;
        unsafe {
            self.rt.FillRectangle(
                &D2D_RECT_F {
                    left: x0,
                    top: y0,
                    right: x1,
                    bottom: y1,
                },
                &b,
            );
        }
        Ok(())
    }

    fn stroke_rect(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        color: Rgba,
        width: f32,
    ) -> Result<()> {
        let b = self.brush(color)?;
        unsafe {
            self.rt.DrawRectangle(
                &D2D_RECT_F {
                    left: x0 + 0.5,
                    top: y0 + 0.5,
                    right: x1 - 0.5,
                    bottom: y1 - 0.5,
                },
                &b,
                width,
                None,
            );
        }
        Ok(())
    }

    fn draw_line(
        &self,
        p0: (f32, f32),
        p1: (f32, f32),
        color: Rgba,
        width: f32,
        round: bool,
    ) -> Result<()> {
        let b = self.brush(color)?;
        unsafe {
            self.rt.DrawLine(
                Vector2 { X: p0.0, Y: p0.1 },
                Vector2 { X: p1.0, Y: p1.1 },
                &b,
                width,
                if round { Some(self.stroke_round) } else { None },
            );
        }
        Ok(())
    }

    fn fill_ellipse(&self, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgba) -> Result<()> {
        let b = self.brush(color)?;
        unsafe {
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: cx, Y: cy },
                    radiusX: rx,
                    radiusY: ry,
                },
                &b,
            );
        }
        Ok(())
    }

    fn draw_rgb_icon(&self, cx: f32, cy: f32, enabled: bool) -> Result<()> {
        let a = if enabled { 215 } else { 120 };
        self.fill_ellipse(cx, cy - 2.2, 3.1, 3.1, Rgba { r: 235, g: 55, b: 60, a })?;
        self.fill_ellipse(cx - 2.2, cy + 1.7, 3.1, 3.1, Rgba { r: 65, g: 215, b: 75, a })?;
        self.fill_ellipse(cx + 2.2, cy + 1.7, 3.1, 3.1, Rgba { r: 65, g: 115, b: 245, a })?;
        self.fill_ellipse(cx, cy + 0.3, 1.2, 1.2, Rgba { r: 245, g: 245, b: 245, a })?;
        Ok(())
    }

    fn draw_eyedropper(&self, cx: f32, cy: f32, color: Rgba) -> Result<()> {
        // 左下先端から右上球部へ 45 度傾いたスポイトアイコン
        self.draw_poly(
            &[
                (cx - 5.2, cy + 5.2),
                (cx - 3.6, cy + 1.6),
                (cx + 0.4, cy - 2.4),
                (cx + 2.4, cy - 0.4),
                (cx - 1.6, cy + 3.6),
            ],
            true,
            false,
            color,
            1.3,
        )?;
        // つば（斜め線）
        self.draw_line((cx - 0.6, cy - 3.6), (cx + 3.6, cy + 0.6), color, 1.5, true)?;
        // 球部（丸端太線）
        self.draw_line((cx + 1.7, cy - 1.7), (cx + 4.3, cy - 4.3), color, 3.6, true)?;
        Ok(())
    }

    fn draw_clock_icon(&self, cx: f32, cy: f32, color: Rgba) -> Result<()> {
        let b = self.brush(color)?;
        unsafe {
            self.rt.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: cx, Y: cy },
                    radiusX: 5.3,
                    radiusY: 5.3,
                },
                &b,
                1.35,
                None,
            );
        }
        self.draw_line((cx, cy), (cx, cy - 3.3), color, 1.35, true)?;
        self.draw_line((cx, cy), (cx + 2.5, cy + 1.5), color, 1.35, true)?;
        Ok(())
    }

    fn draw_spin_arrows(&self, left_x: f32, cy: f32, color: Rgba) -> Result<()> {
        self.draw_poly(
            &[(left_x, cy), (left_x + 5.0, cy - 4.5), (left_x + 5.0, cy + 4.5)],
            true,
            true,
            color,
            1.0,
        )?;
        self.draw_poly(
            &[
                (left_x + 13.0, cy),
                (left_x + 8.0, cy - 4.5),
                (left_x + 8.0, cy + 4.5),
            ],
            true,
            true,
            color,
            1.0,
        )?;
        Ok(())
    }

    fn draw_text(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        rect: [f32; 4],
        color: Rgba,
    ) -> Result<()> {
        let [x0, y0, x1, y1] = rect;
        if text.is_empty() || x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        let wide = to_wide(text);
        let b = self.brush(color)?;
        unsafe {
            if let Ok(layout) = self
                .fx
                .dwrite
                .CreateTextLayout(&wide, fmt, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
            {
                self.rt.DrawTextLayout(
                    Vector2 { X: x0, Y: y0 },
                    &layout,
                    &b,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
        Ok(())
    }

    fn draw_poly(
        &self,
        pts: &[(f32, f32)],
        closed: bool,
        filled: bool,
        color: Rgba,
        stroke_w: f32,
    ) -> Result<()> {
        if pts.len() < 2 {
            return Ok(());
        }
        let geom = unsafe {
            self.fx
                .d2d
                .CreatePathGeometry()
                .context("CreatePathGeometry に失敗")?
        };
        let sink = unsafe { geom.Open().context("PathGeometry::Open に失敗")? };
        unsafe {
            sink.BeginFigure(
                Vector2 {
                    X: pts[0].0,
                    Y: pts[0].1,
                },
                if filled {
                    D2D1_FIGURE_BEGIN_FILLED
                } else {
                    D2D1_FIGURE_BEGIN_HOLLOW
                },
            );
            for &(px, py) in &pts[1..] {
                sink.AddLine(Vector2 { X: px, Y: py });
            }
            sink.EndFigure(if closed {
                D2D1_FIGURE_END_CLOSED
            } else {
                D2D1_FIGURE_END_OPEN
            });
            sink.Close().context("GeometrySink::Close に失敗")?;
        }
        let b = self.brush(color)?;
        unsafe {
            if filled {
                self.rt.FillGeometry(&geom, &b, None);
            } else {
                self.rt
                    .DrawGeometry(&geom, &b, stroke_w, Some(self.stroke_round));
            }
        }
        Ok(())
    }

    fn draw_card(
        &self,
        card: &EffectCard,
        top: f32,
        height: f32,
        draw_top_divider: bool,
    ) -> Result<()> {
        let w = self.logical_w;
        // 半透明時の二重合成を防ぐためヘッダーと本体領域を重なりなく塗る
        self.fill_rect(0.0, top, w, top + HEADER_HEIGHT, self.theme.header_bg)?;
        if height > HEADER_HEIGHT {
            self.fill_rect(0.0, top + HEADER_HEIGHT, w, top + height, self.theme.panel_bg)?;
        }
        if draw_top_divider {
            self.draw_line(
                (0.0, top + 0.5),
                (w, top + 0.5),
                self.theme.window_border,
                1.0,
                false,
            )?;
        }

        let text_col = if card.enabled {
            self.theme.text
        } else {
            self.theme.text_disable
        };
        let muted = self.theme.text_disable;

        // 左端の開閉 ▼
        let cy = top + HEADER_HEIGHT * 0.5;
        self.draw_poly(
            &[(5.5, cy - 2.5), (12.5, cy - 2.5), (9.0, cy + 3.5)],
            true,
            true,
            self.theme.chevron,
            1.0,
        )?;

        // タイトル（オブジェクト本体カードは 5 アイコン、フィルタはリンク無しの 4 アイコン）
        let show_link_icon = card.is_object_base;
        let title_right = if !self.show_header_icons {
            w - 10.0
        } else if show_link_icon {
            w - 118.0
        } else {
            w - 97.0
        };
        self.draw_text(
            &card.title,
            &self.fmt_title,
            [22.0, top, title_right, top + HEADER_HEIGHT],
            text_col,
        )?;

        // 右側ヘッダーアイコン（本体 5 個 / フィルタ 4 個）
        if self.show_header_icons {
            self.draw_header_icons(top, card.enabled, card.locked, show_link_icon)?;
        }

        // 各行
        let mut y = top + HEADER_HEIGHT;
        for row in &card.rows {
            let rh = row_height(row, self.row_h);
            self.draw_row(row, y, rh, card.enabled, muted)?;
            y += rh;
        }
        Ok(())
    }

    fn draw_header_icons(
        &self,
        top: f32,
        enabled: bool,
        locked: bool,
        show_link: bool,
    ) -> Result<()> {
        let cy = top + HEADER_HEIGHT * 0.5;
        let bright = self.theme.text;
        let dim = self.theme.text_disable;

        // 1. 有効/無効チェックボックス (右端)
        let cx = self.logical_w - 22.0;
        let cb_top = cy - 7.5;
        self.fill_rect(cx, cb_top, cx + 15.0, cb_top + 15.0, self.theme.button_body)?;
        self.stroke_rect(cx, cb_top, cx + 15.0, cb_top + 15.0, self.theme.border, 1.0)?;
        if enabled {
            self.draw_checkmark(cx + 2.5, cb_top + 2.5, 10.0, bright, 1.8)?;
        }

        // 2. 鍵アイコン
        let lx = cx - 21.0;
        let lock_col = if locked { bright } else { dim };
        self.fill_rect(lx + 1.5, cy - 0.5, lx + 10.5, cy + 5.5, lock_col)?;
        let geom = unsafe { self.fx.d2d.CreatePathGeometry()? };
        let sink = unsafe { geom.Open()? };
        unsafe {
            sink.BeginFigure(Vector2 { X: lx + 3.0, Y: cy - 0.5 }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: Vector2 { X: lx + 3.0, Y: cy - 6.0 },
                point2: Vector2 { X: lx + 9.0, Y: cy - 6.0 },
                point3: Vector2 { X: lx + 9.0, Y: cy - 0.5 },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            let b = self.brush(lock_col)?;
            self.rt.DrawGeometry(&geom, &b, 1.4, None);
        }

        // 3. リセット（円弧矢印風）
        let rx = lx - 22.0;
        let arc_pts = [
            (rx + 2.0, cy - 1.0),
            (rx + 3.5, cy - 4.0),
            (rx + 7.5, cy - 4.5),
            (rx + 10.0, cy - 2.0),
        ];
        self.draw_poly(&arc_pts, false, false, bright, 1.5)?;
        self.draw_poly(
            &[(rx + 10.5, cy - 5.0), (rx + 10.5, cy - 0.8), (rx + 6.5, cy - 1.0)],
            true,
            true,
            bright,
            1.0,
        )?;
        let arc_pts2 = [
            (rx + 10.0, cy + 1.0),
            (rx + 8.5, cy + 4.0),
            (rx + 4.5, cy + 4.5),
            (rx + 2.0, cy + 2.0),
        ];
        self.draw_poly(&arc_pts2, false, false, bright, 1.5)?;
        self.draw_poly(
            &[(rx + 1.5, cy + 5.0), (rx + 1.5, cy + 0.8), (rx + 5.5, cy + 1.0)],
            true,
            true,
            bright,
            1.0,
        )?;

        // 4. メニュー（箇条書き 3 行）
        let mx = rx - 22.0;
        for row_i in -1..=1 {
            let yy = cy + (row_i as f32) * 3.8;
            self.fill_rect(mx, yy - 0.9, mx + 1.9, yy + 0.9, bright)?;
            self.draw_line((mx + 3.8, yy), (mx + 11.5, yy), bright, 1.5, true)?;
        }

        if !show_link {
            return Ok(());
        }

        // 5. リンク（斜め鎖 2 輪・オブジェクト本体カードのみ）
        let kx = mx - 21.0;
        let link_cx = kx + 6.0;
        let prev_xf = unsafe {
            let mut xf = Matrix3x2::identity();
            self.rt.GetTransform(&mut xf);
            xf
        };
        let rot = Matrix3x2 {
            M11: 0.70710677,
            M12: -0.70710677,
            M21: 0.70710677,
            M22: 0.70710677,
            M31: link_cx - 0.70710677 * link_cx - 0.70710677 * cy,
            M32: cy + 0.70710677 * link_cx - 0.70710677 * cy,
        };
        let rot_xf = Matrix3x2 {
            M11: rot.M11 * prev_xf.M11,
            M12: rot.M12 * prev_xf.M22,
            M21: rot.M21 * prev_xf.M11,
            M22: rot.M22 * prev_xf.M22,
            M31: rot.M31 * prev_xf.M11 + prev_xf.M31,
            M32: rot.M32 * prev_xf.M22 + prev_xf.M32,
        };
        let b = self.brush(bright)?;
        unsafe {
            self.rt.SetTransform(&rot_xf);
            let left_link = windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: link_cx - 6.0,
                    top: cy - 2.3,
                    right: link_cx + 0.8,
                    bottom: cy + 2.3,
                },
                radiusX: 2.2,
                radiusY: 2.2,
            };
            let right_link = windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: link_cx - 0.8,
                    top: cy - 2.3,
                    right: link_cx + 6.0,
                    bottom: cy + 2.3,
                },
                radiusX: 2.2,
                radiusY: 2.2,
            };
            self.rt.DrawRoundedRectangle(&left_link, &b, 1.35, None);
            self.rt.DrawRoundedRectangle(&right_link, &b, 1.35, None);
            self.rt.SetTransform(&prev_xf);
        }
        Ok(())
    }

    fn draw_checkmark(
        &self,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
        stroke_w: f32,
    ) -> Result<()> {
        self.draw_poly(
            &[
                (x, y + size * 0.52),
                (x + size * 0.36, y + size * 0.88),
                (x + size, y + size * 0.14),
            ],
            false,
            false,
            color,
            stroke_w,
        )
    }

    fn draw_row(
        &self,
        row: &UiRow,
        y: f32,
        rh: f32,
        card_enabled: bool,
        muted: Rgba,
    ) -> Result<()> {
        let text_col = if card_enabled {
            self.theme.text
        } else {
            muted
        };
        let pad_x = 12.0;
        let btn_x0 = pad_x;
        let btn_x1 = btn_x0 + self.header_w;
        let ctrl_y0 = y + CTRL_PAD_Y;
        let ctrl_y1 = y + rh - CTRL_PAD_Y;
        let ctrl_cy = (ctrl_y0 + ctrl_y1) * 0.5;
        let right_x1 = self.logical_w - 10.0;

        match row {
            UiRow::GroupHeader { label } => {
                self.draw_line(
                    (pad_x, y + 0.5),
                    (right_x1, y + 0.5),
                    self.theme.grouping_sep,
                    1.0,
                    false,
                )?;
                let gy = y + rh * 0.5 + 1.0;
                self.draw_poly(
                    &[
                        (pad_x + 12.0, gy - 2.0),
                        (pad_x + 15.5, gy + 2.0),
                        (pad_x + 19.0, gy - 2.0),
                    ],
                    false,
                    false,
                    muted,
                    1.4,
                )?;
                self.draw_text(
                    label,
                    &self.fmt_group,
                    [pad_x + 28.0, y + 1.0, right_x1, y + rh],
                    muted,
                )?;
            }
            UiRow::Separator { label } => {
                let sy = y + rh * 0.5;
                if label.is_empty() {
                    self.draw_line((pad_x, sy), (right_x1, sy), self.theme.grouping_sep, 1.0, false)?;
                } else {
                    let lw = (label.chars().count() as f32 * 9.5 + 8.0).min(self.logical_w * 0.5);
                    self.draw_text(label, &self.fmt_group, [pad_x, y, pad_x + lw, y + rh], muted)?;
                    self.draw_line(
                        (pad_x + lw + 4.0, sy),
                        (right_x1, sy),
                        self.theme.grouping_sep,
                        1.0,
                        false,
                    )?;
                }
            }
            UiRow::Track {
                label,
                formatted,
                norm_pos,
                has_motion,
                timecontrol,
                start_formatted,
                end_formatted,
                start_norm_pos,
                end_norm_pos,
                ..
            } => {
                let arrow_col = self.theme.spin_arrow;
                if self.track_display == TrackDisplayMode::AviUtl2 && *has_motion {
                    // 1. 左ボタン（通常枠線＋時間制御時は右端に時計アイコン）
                    self.fill_rect(btn_x0, ctrl_y0, btn_x1, ctrl_y1, self.theme.button_body)?;
                    self.stroke_rect(btn_x0, ctrl_y0, btn_x1, ctrl_y1, self.theme.border, 1.0)?;
                    if *timecontrol {
                        self.draw_text(
                            label,
                            &self.fmt_label_center,
                            [btn_x0 + 2.0, ctrl_y0, (btn_x1 - 18.0).max(btn_x0 + 20.0), ctrl_y1],
                            text_col,
                        )?;
                        self.draw_clock_icon(btn_x1 - 10.0, ctrl_cy, text_col)?;
                    } else {
                        self.draw_text(
                            label,
                            &self.fmt_label_center,
                            [btn_x0 + 2.0, ctrl_y0, btn_x1 - 2.0, ctrl_y1],
                            text_col,
                        )?;
                    }

                    // 2. 左 < > 矢印
                    self.draw_spin_arrows(btn_x1 + 3.0, ctrl_cy, arrow_col)?;

                    // 3. 始点 / 終点 分割バー
                    let bar_x0 = btn_x1 + 18.0;
                    let bar_x1 = right_x1 - 18.0;
                    let mid_x = (bar_x0 + bar_x1) * 0.5;
                    let l_x0 = bar_x0;
                    let l_x1 = mid_x - 1.0;
                    let r_x0 = mid_x + 1.0;
                    let r_x1 = bar_x1;

                    if l_x1 > l_x0 + 14.0 {
                        // 左半分（現在区間の始点値）
                        self.fill_rect(l_x0, ctrl_y0, l_x1, ctrl_y1, self.theme.track_bg)?;
                        self.draw_line((l_x0, ctrl_y0 + 0.5), (l_x1, ctrl_y0 + 0.5), self.theme.track_border, 1.0, false)?;
                        self.draw_line((l_x0, ctrl_y1 - 0.5), (l_x1, ctrl_y1 - 0.5), self.theme.track_border, 1.0, false)?;
                        for dx in [0.5f32, 3.5] {
                            self.draw_line((l_x0 + dx, ctrl_y0), (l_x0 + dx, ctrl_y1), self.theme.border, 1.0, false)?;
                        }
                        self.draw_line((l_x1 - 0.5, ctrl_y0), (l_x1 - 0.5, ctrl_y1), self.theme.border, 1.0, false)?;
                        let inner_l0 = l_x0 + 5.0;
                        let inner_l1 = (l_x1 - 2.5).max(inner_l0);
                        let tl = start_norm_pos.clamp(0.0, 1.0);
                        let thumb_lx = inner_l0 + (inner_l1 - inner_l0) * tl;
                        self.fill_rect(thumb_lx - 1.8, ctrl_y0 + 1.0, thumb_lx + 1.8, ctrl_y1 - 1.0, self.theme.thumb_body)?;
                        self.draw_text(
                            start_formatted,
                            &self.fmt_value_center,
                            [l_x0 + 4.0, ctrl_y0, l_x1 - 2.0, ctrl_y1],
                            text_col,
                        )?;
                    }
                    if r_x1 > r_x0 + 14.0 {
                        // 右半分（現在区間の終点値）
                        self.fill_rect(r_x0, ctrl_y0, r_x1, ctrl_y1, self.theme.track_bg)?;
                        self.draw_line((r_x0, ctrl_y0 + 0.5), (r_x1, ctrl_y0 + 0.5), self.theme.track_border, 1.0, false)?;
                        self.draw_line((r_x0, ctrl_y1 - 0.5), (r_x1, ctrl_y1 - 0.5), self.theme.track_border, 1.0, false)?;
                        self.draw_line((r_x0 + 0.5, ctrl_y0), (r_x0 + 0.5, ctrl_y1), self.theme.border, 1.0, false)?;
                        for dx in [0.5f32, 3.5] {
                            self.draw_line((r_x1 - dx, ctrl_y0), (r_x1 - dx, ctrl_y1), self.theme.border, 1.0, false)?;
                        }
                        let inner_r0 = r_x0 + 2.5;
                        let inner_r1 = (r_x1 - 5.0).max(inner_r0);
                        let tr = end_norm_pos.clamp(0.0, 1.0);
                        let thumb_rx = inner_r0 + (inner_r1 - inner_r0) * tr;
                        self.fill_rect(thumb_rx - 1.8, ctrl_y0 + 1.0, thumb_rx + 1.8, ctrl_y1 - 1.0, self.theme.thumb_body)?;
                        self.draw_text(
                            end_formatted,
                            &self.fmt_value_center,
                            [r_x0 + 2.0, ctrl_y0, r_x1 - 4.0, ctrl_y1],
                            text_col,
                        )?;
                    }

                    // 4. 右 < > 矢印
                    self.draw_spin_arrows(right_x1 - 15.0, ctrl_cy, arrow_col)?;
                } else {
                    // 静止項目または「現在値」モード: 単一バー
                    let btn_border = if *has_motion {
                        self.theme.slider_cursor
                    } else {
                        self.theme.border
                    };
                    self.fill_rect(btn_x0, ctrl_y0, btn_x1, ctrl_y1, self.theme.button_body)?;
                    self.stroke_rect(btn_x0, ctrl_y0, btn_x1, ctrl_y1, btn_border, 1.0)?;
                    self.draw_text(
                        label,
                        &self.fmt_label_center,
                        [btn_x0 + 3.0, ctrl_y0, btn_x1 - 3.0, ctrl_y1],
                        text_col,
                    )?;

                    let bar_x0 = btn_x1 + 10.0;
                    let bar_x1 = right_x1 - 24.0;
                    if bar_x1 > bar_x0 + 20.0 {
                        self.fill_rect(bar_x0, ctrl_y0, bar_x1, ctrl_y1, self.theme.track_bg)?;
                        self.draw_line(
                            (bar_x0, ctrl_y0 + 0.5),
                            (bar_x1, ctrl_y0 + 0.5),
                            self.theme.track_border,
                            1.0,
                            false,
                        )?;
                        self.draw_line(
                            (bar_x0, ctrl_y1 - 0.5),
                            (bar_x1, ctrl_y1 - 0.5),
                            self.theme.track_border,
                            1.0,
                            false,
                        )?;
                        for dx in [0.5f32, 3.5] {
                            self.draw_line(
                                (bar_x0 + dx, ctrl_y0),
                                (bar_x0 + dx, ctrl_y1),
                                self.theme.border,
                                1.0,
                                false,
                            )?;
                            self.draw_line(
                                (bar_x1 - dx, ctrl_y0),
                                (bar_x1 - dx, ctrl_y1),
                                self.theme.border,
                                1.0,
                                false,
                            )?;
                        }

                        let inner_x0 = bar_x0 + 5.0;
                        let inner_x1 = bar_x1 - 5.0;
                        let t = norm_pos.clamp(0.0, 1.0);
                        let thumb_x = inner_x0 + (inner_x1 - inner_x0) * t;
                        let thumb_col = if *has_motion {
                            self.theme.slider_cursor
                        } else {
                            self.theme.thumb_body
                        };
                        self.fill_rect(
                            thumb_x - 2.0,
                            ctrl_y0 + 1.0,
                            thumb_x + 2.0,
                            ctrl_y1 - 1.0,
                            thumb_col,
                        )?;

                        self.draw_text(
                            formatted,
                            &self.fmt_value_center,
                            [bar_x0 + 4.0, ctrl_y0, bar_x1 - 4.0, ctrl_y1],
                            text_col,
                        )?;
                    }

                    // 右端 < > 微調整ボタン（テーマ連動三角）
                    self.draw_spin_arrows(right_x1 - 15.0, ctrl_cy, arrow_col)?;
                }
            }
            UiRow::Select { label, value } => {
                // 左ラベル（枠なし・中央揃え）
                self.draw_text(
                    label,
                    &self.fmt_label_center,
                    [btn_x0, ctrl_y0, btn_x1, ctrl_y1],
                    text_col,
                )?;
                // 右ドロップダウンボックス
                let box_x0 = btn_x1 + 10.0;
                let box_x1 = right_x1;
                self.fill_rect(box_x0, ctrl_y0, box_x1, ctrl_y1, self.theme.button_body)?;
                self.stroke_rect(box_x0, ctrl_y0, box_x1, ctrl_y1, self.theme.border, 1.0)?;
                self.draw_text(
                    value,
                    &self.fmt_value_left,
                    [box_x0 + 6.0, ctrl_y0, box_x1 - 20.0, ctrl_y1],
                    text_col,
                )?;
                // 右端 ▼
                let dx = box_x1 - 11.0;
                self.draw_poly(
                    &[
                        (dx - 4.0, ctrl_cy - 2.0),
                        (dx + 4.0, ctrl_cy - 2.0),
                        (dx, ctrl_cy + 3.0),
                    ],
                    true,
                    true,
                    text_col,
                    1.0,
                )?;
            }
            UiRow::Check { label, checked } => {
                let sz = (rh - 4.0).clamp(14.0, 20.0);
                let cx0 = pad_x + 1.0;
                let cy0 = y + (rh - sz) * 0.5;
                self.fill_rect(cx0, cy0, cx0 + sz, cy0 + sz, self.theme.button_body)?;
                self.stroke_rect(cx0, cy0, cx0 + sz, cy0 + sz, self.theme.border, 1.0)?;
                if *checked {
                    self.draw_checkmark(cx0 + sz * 0.2, cy0 + sz * 0.22, sz * 0.58, text_col, 2.0)?;
                }
                self.draw_text(
                    label,
                    &self.fmt_label_left,
                    [cx0 + sz + 14.0, y, right_x1, y + rh],
                    text_col,
                )?;
            }
            UiRow::Color { label, hex, rgba } => {
                let ctrl_h = ctrl_y1 - ctrl_y0;
                // 1. 左ボタン（色ラベル + RGB 3円アイコン）
                self.fill_rect(btn_x0, ctrl_y0, btn_x1, ctrl_y1, self.theme.button_body)?;
                self.stroke_rect(btn_x0, ctrl_y0, btn_x1, ctrl_y1, self.theme.border, 1.0)?;
                self.draw_text(
                    label,
                    &self.fmt_label_center,
                    [btn_x0 + 2.0, ctrl_y0, (btn_x1 - 16.0).max(btn_x0 + 20.0), ctrl_y1],
                    text_col,
                )?;
                self.draw_rgb_icon(btn_x1 - 9.5, ctrl_cy, card_enabled)?;

                // 狭いパネル幅（220〜280px）でも RGB 数値が消えにくいよう間隔と幅を自動調整
                let base_avail = (right_x1 - (btn_x1 + 3.0)).max(0.0);
                let is_narrow = base_avail < 180.0;
                let is_very_narrow = base_avail < 150.0;
                let gap_hex = if is_narrow { 3.0 } else { 5.0 };
                let gap_spoit = 2.0;
                let gap_sw = if is_narrow { 3.0 } else { 5.0 };
                let gap_rgb = if is_narrow { 4.0 } else { 7.0 };

                // 2. 16進ボックス（小文字 #ffffff 等）
                let hex_x0 = btn_x1 + gap_hex;
                let avail = (right_x1 - hex_x0).max(0.0);
                let hex_w = if is_narrow {
                    let max_hex = (avail - (gap_spoit + ctrl_h + gap_sw + ctrl_h + gap_rgb + 48.0)).max(50.0);
                    (avail * 0.40).clamp(50.0, 68.0).min(max_hex).min(avail)
                } else {
                    (avail * 0.36).clamp(62.0, 94.0).min(avail)
                };
                let hex_x1 = hex_x0 + hex_w;
                let hex_fmt = if is_very_narrow {
                    &self.fmt_compact_center
                } else {
                    &self.fmt_value_center
                };
                if hex_x1 > hex_x0 + 8.0 {
                    self.fill_rect(hex_x0, ctrl_y0, hex_x1, ctrl_y1, self.theme.button_body)?;
                    self.stroke_rect(hex_x0, ctrl_y0, hex_x1, ctrl_y1, self.theme.border, 1.0)?;
                    self.draw_text(
                        hex,
                        hex_fmt,
                        [hex_x0 + 2.0, ctrl_y0, hex_x1 - 2.0, ctrl_y1],
                        text_col,
                    )?;
                }

                // 3. スポイトボタン（正方形）
                let spoit_x0 = hex_x1 + gap_spoit;
                let spoit_x1 = spoit_x0 + ctrl_h;
                if spoit_x1 <= right_x1 + 1.0 {
                    self.fill_rect(spoit_x0, ctrl_y0, spoit_x1, ctrl_y1, self.theme.button_body)?;
                    self.stroke_rect(spoit_x0, ctrl_y0, spoit_x1, ctrl_y1, self.theme.border, 1.0)?;
                    self.draw_eyedropper((spoit_x0 + spoit_x1) * 0.5, ctrl_cy, text_col)?;
                }

                // 4. 色スウォッチ正方形
                let sw_x0 = spoit_x1 + gap_sw;
                let sw_x1 = sw_x0 + ctrl_h;
                if sw_x1 <= right_x1 + 1.0 {
                    if let Some([r, g, b, a]) = rgba {
                        if *a < 255 {
                            self.fill_rect(sw_x0, ctrl_y0, sw_x1, ctrl_y1, Rgba::from_hex(0x2a2a2a))?;
                        }
                        self.fill_rect(
                            sw_x0,
                            ctrl_y0,
                            sw_x1,
                            ctrl_y1,
                            Rgba {
                                r: *r,
                                g: *g,
                                b: *b,
                                a: *a,
                            },
                        )?;
                    } else {
                        self.fill_rect(sw_x0, ctrl_y0, sw_x1, ctrl_y1, Rgba::from_hex(0x2a2a2a))?;
                        self.draw_line(
                            (sw_x0, ctrl_y1),
                            (sw_x1, ctrl_y0),
                            Rgba::from_hex(0xc04040),
                            1.3,
                            false,
                        )?;
                    }
                    self.stroke_rect(sw_x0, ctrl_y0, sw_x1, ctrl_y1, self.theme.border, 1.0)?;
                }

                // 5. RGB 数値テキスト（枠なし、残幅 24px 以上で表示）
                let rgb_x0 = sw_x1 + gap_rgb;
                let rgb_fmt = if is_very_narrow {
                    &self.fmt_compact_left
                } else {
                    &self.fmt_value_left
                };
                if let Some([r, g, b, a]) = rgba
                    && right_x1 - rgb_x0 >= 24.0
                {
                    let rgb_text = if *a < 255 {
                        format!("{r},{g},{b},{a}")
                    } else {
                        format!("{r},{g},{b}")
                    };
                    self.draw_text(
                        &rgb_text,
                        rgb_fmt,
                        [rgb_x0, ctrl_y0, right_x1, ctrl_y1],
                        text_col,
                    )?;
                }
            }
            UiRow::Text {
                label,
                value,
                multiline,
            } => {
                self.draw_text(
                    label,
                    &self.fmt_label_center,
                    [btn_x0, y + 2.0, btn_x1, y + rh - 2.0],
                    text_col,
                )?;
                let box_x0 = btn_x1 + 10.0;
                let box_x1 = right_x1;
                self.fill_rect(box_x0, ctrl_y0, box_x1, ctrl_y1, self.theme.track_bg)?;
                self.stroke_rect(box_x0, ctrl_y0, box_x1, ctrl_y1, self.theme.border, 1.0)?;
                let (fmt, top_pad) = if *multiline {
                    (&self.fmt_value_multi, 3.0)
                } else {
                    (&self.fmt_value_left, 1.0)
                };
                self.draw_text(
                    value,
                    fmt,
                    [box_x0 + 6.0, ctrl_y0 + top_pad, box_x1 - 6.0, ctrl_y1 - 1.0],
                    text_col,
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspector::{EffectCard, ObjectFlags, ObjectSnapshot, UiRow};

    #[test]
    fn renders_framebuffer_mockup_png() {
        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 0,
            frame_end: 100,
            scene_frame: 0.0,
            section_count: 1,
            current_section: 0,
            section_frames: vec![0],
            flags: ObjectFlags::default(),
            cards: vec![EffectCard {
                title: "フレームバッファ [基本出力]".to_string(),
                effect_names: vec!["フレームバッファ".to_string(), "基本出力".to_string()],
                effect_ids: vec![1, 2],
                enabled: true,
                locked: false,
                is_io_merged: true,
                is_object_base: true,
                rows: vec![
                    UiRow::GroupHeader {
                        label: "描画".to_string(),
                    },
                    UiRow::Track {
                        label: "X".to_string(),
                        value: 0.0,
                        formatted: "0".to_string(),
                        norm_pos: 0.5,
                        has_motion: false,
                        motion_mode: None,
                        timecontrol: false,
                        twopoint: false,
                        start_value: 0.0,
                        end_value: 0.0,
                        start_formatted: "0".to_string(),
                        end_formatted: "0".to_string(),
                        start_norm_pos: 0.5,
                        end_norm_pos: 0.5,
                        min: -2000.0,
                        max: 2000.0,
                    },
                    UiRow::Track {
                        label: "Y".to_string(),
                        value: 0.0,
                        formatted: "0".to_string(),
                        norm_pos: 0.5,
                        has_motion: false,
                        motion_mode: None,
                        timecontrol: false,
                        twopoint: false,
                        start_value: 0.0,
                        end_value: 0.0,
                        start_formatted: "0".to_string(),
                        end_formatted: "0".to_string(),
                        start_norm_pos: 0.5,
                        end_norm_pos: 0.5,
                        min: -2000.0,
                        max: 2000.0,
                    },
                    UiRow::Track {
                        label: "拡大率".to_string(),
                        value: 100.0,
                        formatted: "100.000".to_string(),
                        norm_pos: 0.2,
                        has_motion: false,
                        motion_mode: None,
                        timecontrol: false,
                        twopoint: false,
                        start_value: 100.0,
                        end_value: 100.0,
                        start_formatted: "100.000".to_string(),
                        end_formatted: "100.000".to_string(),
                        start_norm_pos: 0.2,
                        end_norm_pos: 0.2,
                        min: 0.0,
                        max: 500.0,
                    },
                    UiRow::Track {
                        label: "透明度".to_string(),
                        value: 0.0,
                        formatted: "0.00".to_string(),
                        norm_pos: 0.0,
                        has_motion: false,
                        motion_mode: None,
                        timecontrol: false,
                        twopoint: false,
                        start_value: 0.0,
                        end_value: 0.0,
                        start_formatted: "0.00".to_string(),
                        end_formatted: "0.00".to_string(),
                        start_norm_pos: 0.0,
                        end_norm_pos: 0.0,
                        min: 0.0,
                        max: 100.0,
                    },
                    UiRow::Select {
                        label: "合成モード".to_string(),
                        value: "通常".to_string(),
                    },
                    UiRow::GroupHeader {
                        label: "フレームバッファ".to_string(),
                    },
                    UiRow::Check {
                        label: "アルファチャンネルを維持".to_string(),
                        checked: true,
                    },
                    UiRow::Check {
                        label: "フレームバッファをクリア".to_string(),
                        checked: false,
                    },
                ],
            }],
        };

        let opts = RenderOptions {
            panel_width: 390.0,
            ui_scale: 2.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        };
        let img = render_snapshot(&snap, &opts).expect("render failed");
        assert!(img.width > 0 && img.height > 0);
        assert_eq!(img.bgra.len(), (img.width * img.height * 4) as usize);

        // BGRA -> RGBA に変換して保存
        let mut rgba = vec![0u8; img.bgra.len()];
        for (dst, src) in rgba.chunks_exact_mut(4).zip(img.bgra.chunks_exact(4)) {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }
        let out_path = std::env::temp_dir().join("setting_panel_su_sample_panel.png");
        image::save_buffer(&out_path, &rgba, img.width, img.height, image::ColorType::Rgba8)
            .expect("save sample_panel.png failed");
    }

    #[test]
    fn renders_stacked_cards_without_gap() {
        let c0 = EffectCard {
            title: "ぼかし".to_string(),
            effect_names: vec!["ぼかし".to_string()],
            effect_ids: vec![1],
            enabled: true,
            locked: false,
            is_io_merged: false,
            is_object_base: false,
            rows: vec![UiRow::Track {
                label: "範囲".to_string(),
                value: 24.0,
                formatted: "24".to_string(),
                norm_pos: 0.24,
                has_motion: false,
                motion_mode: None,
                timecontrol: false,
                twopoint: false,
                start_value: 24.0,
                end_value: 24.0,
                start_formatted: "24".to_string(),
                end_formatted: "24".to_string(),
                start_norm_pos: 0.24,
                end_norm_pos: 0.24,
                min: 0.0,
                max: 100.0,
            }],
        };
        let c1 = EffectCard {
            title: "色調補正".to_string(),
            effect_names: vec!["色調補正".to_string()],
            effect_ids: vec![2],
            enabled: false,
            locked: false,
            is_io_merged: false,
            is_object_base: false,
            rows: vec![UiRow::Check {
                label: "飽和する".to_string(),
                checked: true,
            }],
        };
        let row_h = Theme::default_aviutl2().item_height;
        let expected_h = ((card_height(&c0, row_h) + card_height(&c1, row_h)) * 2.0).round() as u32;
        let boundary_y = (card_height(&c0, row_h) * 2.0).round() as u32;

        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 0,
            frame_end: 100,
            scene_frame: 0.0,
            section_count: 1,
            current_section: 0,
            section_frames: vec![0],
            flags: ObjectFlags::default(),
            cards: vec![c0, c1],
        };
        let opts = RenderOptions {
            panel_width: 360.0,
            ui_scale: 2.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        };
        let img = render_snapshot(&snap, &opts).expect("render failed");
        assert_eq!(img.height, expected_h, "card gap should be zero");

        let stride = (img.width * 4) as usize;
        for y in (boundary_y - 2)..=(boundary_y + 2) {
            let row = &img.bgra[(y as usize * stride)..((y as usize + 1) * stride)];
            for (x, px) in row.chunks_exact(4).enumerate() {
                assert_eq!(px[3], 255, "transparent pixel at ({x}, {y}) near card boundary");
            }
        }
    }

    #[test]
    fn renders_color_row_aviutl2_layout() {
        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 0,
            frame_end: 100,
            scene_frame: 0.0,
            section_count: 1,
            current_section: 0,
            section_frames: vec![0],
            flags: ObjectFlags::default(),
            cards: vec![EffectCard {
                title: "図形".to_string(),
                effect_names: vec!["図形".to_string()],
                effect_ids: vec![1],
                enabled: true,
                locked: false,
                is_io_merged: false,
                is_object_base: true,
                rows: vec![UiRow::Color {
                    label: "色".to_string(),
                    hex: "#44bbff".to_string(),
                    rgba: Some([68, 187, 255, 255]),
                }],
            }],
        };
        let opts = RenderOptions {
            panel_width: 360.0,
            ui_scale: 2.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        };
        let img = render_snapshot(&snap, &opts).expect("render failed");
        let blue_pixels = img
            .bgra
            .chunks_exact(4)
            .filter(|px| px[0] > 200 && px[2] < 100 && px[3] == 255)
            .count();
        assert!(
            blue_pixels > 200,
            "expected blue swatch pixels in rendered color row, got {blue_pixels}"
        );
    }

    #[test]
    fn renders_timecontrol_split_and_current_value_modes() {
        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 10,
            frame_end: 70,
            scene_frame: 55.0,
            section_count: 2,
            current_section: 1,
            section_frames: vec![10, 40],
            flags: ObjectFlags::default(),
            cards: vec![EffectCard {
                title: "単色化".to_string(),
                effect_names: vec!["単色化".to_string()],
                effect_ids: vec![1],
                enabled: true,
                locked: false,
                is_io_merged: false,
                is_object_base: false,
                rows: vec![UiRow::Track {
                    label: "強さ".to_string(),
                    value: 75.0,
                    formatted: "75.0".to_string(),
                    norm_pos: 0.75,
                    has_motion: true,
                    motion_mode: Some("直線移動(時間制御)".to_string()),
                    timecontrol: true,
                    twopoint: false,
                    start_value: 100.0,
                    end_value: 0.0,
                    start_formatted: "100.0".to_string(),
                    end_formatted: "0.0".to_string(),
                    start_norm_pos: 1.0,
                    end_norm_pos: 0.0,
                    min: 0.0,
                    max: 100.0,
                }],
            }],
        };
        let opts_split = RenderOptions {
            panel_width: 390.0,
            ui_scale: 2.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        };
        let opts_curr = RenderOptions {
            track_display: TrackDisplayMode::CurrentValue,
            ..opts_split.clone()
        };
        let img_split = render_snapshot(&snap, &opts_split).expect("split render failed");
        let img_curr = render_snapshot(&snap, &opts_curr).expect("current render failed");
        assert_eq!(img_split.width, img_curr.width);
        assert_eq!(img_split.height, img_curr.height);
        assert_ne!(
            img_split.bgra, img_curr.bgra,
            "AviUtl2 split mode and CurrentValue mode should produce different images"
        );
    }

    #[test]
    fn semi_transparent_header_does_not_double_blend() {
        let mut theme = Theme::default_aviutl2();
        theme.panel_bg = theme.panel_bg.with_alpha(128);
        theme.header_bg = theme.header_bg.with_alpha(128);
        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 0,
            frame_end: 100,
            scene_frame: 0.0,
            section_count: 1,
            current_section: 0,
            section_frames: vec![0],
            flags: ObjectFlags::default(),
            cards: vec![EffectCard {
                title: "ぼかし".to_string(),
                effect_names: vec!["ぼかし".to_string()],
                effect_ids: vec![1],
                enabled: true,
                locked: false,
                is_io_merged: false,
                is_object_base: false,
                rows: vec![UiRow::Check {
                    label: "固定".to_string(),
                    checked: false,
                }],
            }],
        };
        let opts = RenderOptions {
            panel_width: 360.0,
            ui_scale: 1.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: false,
            track_display: TrackDisplayMode::AviUtl2,
            theme,
        };
        let img = render_snapshot(&snap, &opts).expect("semi render failed");
        let stride = (img.width * 4) as usize;
        // ヘッダー右側余白とカード本体右側余白の alpha が二重合成されず ~128 になること
        let header_a = img.bgra[(12 * stride) + (300 * 4) + 3];
        let body_a = img.bgra[(38 * stride) + (300 * 4) + 3];
        assert!(
            header_a.abs_diff(128) <= 2,
            "header alpha should be ~128 without double blend, got {header_a}"
        );
        assert!(
            body_a.abs_diff(128) <= 2,
            "body alpha should be ~128, got {body_a}"
        );
    }

    #[test]
    fn clamps_tall_panel_without_right_transparent_margin() {
        let cards: Vec<EffectCard> = (0..60)
            .map(|i| EffectCard {
                title: format!("フィルタ{i}"),
                effect_names: vec![format!("フィルタ{i}")],
                effect_ids: vec![i + 1],
                enabled: true,
                locked: false,
                is_io_merged: false,
                is_object_base: false,
                rows: vec![UiRow::Check {
                    label: "有効".to_string(),
                    checked: true,
                }],
            })
            .collect();
        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 0,
            frame_end: 100,
            scene_frame: 0.0,
            section_count: 1,
            current_section: 0,
            section_frames: vec![0],
            flags: ObjectFlags::default(),
            cards,
        };
        let opts = RenderOptions {
            panel_width: 400.0,
            ui_scale: 2.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        };
        let img = render_snapshot(&snap, &opts).expect("tall render failed");
        assert_eq!(img.height, MAX_TEXTURE_DIM);
        let stride = (img.width * 4) as usize;
        let right_x = (img.width - 1) as usize;
        let mid_y = (img.height / 2) as usize;
        assert_eq!(
            img.bgra[mid_y * stride + right_x * 4 + 3],
            255,
            "rightmost column should be opaque without empty margin"
        );
    }

    #[test]
    fn clamps_excessive_scroll_y() {
        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 0,
            frame_end: 100,
            scene_frame: 0.0,
            section_count: 1,
            current_section: 0,
            section_frames: vec![0],
            flags: ObjectFlags::default(),
            cards: vec![EffectCard {
                title: "ぼかし".to_string(),
                effect_names: vec!["ぼかし".to_string()],
                effect_ids: vec![1],
                enabled: true,
                locked: false,
                is_io_merged: false,
                is_object_base: false,
                rows: vec![UiRow::Check {
                    label: "固定".to_string(),
                    checked: true,
                }],
            }],
        };
        let opts = RenderOptions {
            panel_width: 360.0,
            ui_scale: 1.0,
            max_height: 40.0,
            scroll_y: 9999.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        };
        let img = render_snapshot(&snap, &opts).expect("scroll clamp render failed");
        let stride = (img.width * 4) as usize;
        let mid_y = (img.height / 2) as usize;
        assert_eq!(
            img.bgra[mid_y * stride + 180 * 4 + 3],
            255,
            "clamped scroll should keep card pixels visible"
        );
    }

    #[test]
    fn renders_narrow_color_row_and_four_icon_filter_card() {
        let snap = ObjectSnapshot {
            object_id: 1,
            layer: 1,
            frame_start: 0,
            frame_end: 100,
            scene_frame: 0.0,
            section_count: 1,
            current_section: 0,
            section_frames: vec![0],
            flags: ObjectFlags::default(),
            cards: vec![EffectCard {
                title: "単色化".to_string(),
                effect_names: vec!["単色化".to_string()],
                effect_ids: vec![2],
                enabled: true,
                locked: false,
                is_io_merged: false,
                is_object_base: false,
                rows: vec![
                    UiRow::Color {
                        label: "色".to_string(),
                        hex: "#44bbff".to_string(),
                        rgba: Some([68, 187, 255, 255]),
                    },
                    UiRow::Text {
                        label: "説明".to_string(),
                        value: "1行目\n2行目".to_string(),
                        multiline: true,
                    },
                ],
            }],
        };
        let opts = RenderOptions {
            panel_width: 220.0,
            ui_scale: 2.0,
            max_height: 0.0,
            scroll_y: 0.0,
            show_header_icons: true,
            track_display: TrackDisplayMode::AviUtl2,
            theme: Theme::default_aviutl2(),
        };
        let img = render_snapshot(&snap, &opts).expect("narrow render failed");
        let blue_pixels = img
            .bgra
            .chunks_exact(4)
            .filter(|px| px[0] > 200 && px[2] < 100 && px[3] == 255)
            .count();
        assert!(
            blue_pixels > 100,
            "expected blue swatch pixels at narrow width 220, got {blue_pixels}"
        );
    }
}
