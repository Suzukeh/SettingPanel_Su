use std::sync::{
    Mutex,
    atomic::{AtomicI32, Ordering},
};
use std::time::{Duration, Instant};

use aviutl2::module::{ScriptModuleCallHandle, ScriptModuleFunctions};

use crate::inspector::{InspectOptions, get_effect_names, inspect_object};
use crate::renderer::{RenderOptions, TrackDisplayMode, render_snapshot};
use crate::style::{CustomColors, Theme, ThemeMode};

const MAX_STORED_PANELS: usize = 64;
const PANEL_TTL: Duration = Duration::from_secs(30);

struct StoredPanel {
    width: i32,
    height: i32,
    bgra: Vec<u8>,
    created_at: Instant,
}

static NEXT_TOKEN: AtomicI32 = AtomicI32::new(1);
static PANEL_STORE: std::sync::LazyLock<Mutex<Vec<(i32, StoredPanel)>>> =
    std::sync::LazyLock::new(|| Mutex::new(Vec::new()));

fn store_panel(width: u32, height: u32, bgra: Vec<u8>) -> i32 {
    let mut token = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
    if token <= 0 {
        NEXT_TOKEN.store(2, Ordering::Relaxed);
        token = 1;
    }
    let now = Instant::now();
    if let Ok(mut store) = PANEL_STORE.lock() {
        store.retain(|(_, p)| now.saturating_duration_since(p.created_at) < PANEL_TTL);
        if store.len() >= MAX_STORED_PANELS {
            let overflow = store.len() + 1 - MAX_STORED_PANELS;
            store.drain(0..overflow);
        }
        store.push((
            token,
            StoredPanel {
                width: width as i32,
                height: height as i32,
                bgra,
                created_at: now,
            },
        ));
    }
    token
}

fn take_panel(token: i32) -> Option<StoredPanel> {
    let mut store = PANEL_STORE.lock().ok()?;
    let pos = store.iter().position(|(t, _)| *t == token)?;
    Some(store.remove(pos).1)
}

fn parse_opts(params: &ScriptModuleCallHandle, index: usize) -> (InspectOptions, RenderOptions) {
    let mut inspect = InspectOptions::default();
    let mut theme_mode = ThemeMode::Default;
    let mut bg_alpha = 1.0f32;
    let mut custom = CustomColors::default();
    let mut render = RenderOptions::default();

    let has_table = params.get_param_type(index) == Some(aviutl2::module::ParamType::Table);
    if has_table {
        if let Ok(v) = params.get_param_table_int(index, "effect_index") {
            inspect.effect_index = v.max(0) as usize;
        }
        if let Ok(Some(v)) = params.get_param_table_str(index, "effect_filter") {
            inspect.effect_filter = v;
        }
        // bool は未設定時に false が返るため、Lua 側から必ず全キーを渡す前提。
        // 念のため整数キーでも受け取れるようにするのではなく、スクリプトから明示的に渡す。
        if let Ok(v) = params.get_param_table_boolean(index, "show_io") {
            inspect.show_io = v;
        }
        if let Ok(v) = params.get_param_table_boolean(index, "merge_io") {
            inspect.merge_io = v;
        }
        if let Ok(v) = params.get_param_table_boolean(index, "show_disabled") {
            inspect.show_disabled = v;
        }
        if let Ok(v) = params.get_param_table_boolean(index, "show_header_icons") {
            render.show_header_icons = v;
        }
        if let Ok(v) = params.get_param_table_float(index, "panel_width")
            && v > 0.0
        {
            render.panel_width = v as f32;
        }
        if let Ok(v) = params.get_param_table_float(index, "ui_scale")
            && v > 0.0
        {
            render.ui_scale = v as f32;
        }
        if let Ok(v) = params.get_param_table_float(index, "max_height") {
            render.max_height = v.max(0.0) as f32;
        }
        if let Ok(v) = params.get_param_table_float(index, "scroll_y") {
            render.scroll_y = v.max(0.0) as f32;
        }
        if let Ok(v) = params.get_param_table_float(index, "bg_alpha") {
            bg_alpha = (v / 100.0).clamp(0.0, 1.0) as f32;
        }
        if let Ok(v) = params.get_param_table_int(index, "theme_mode") {
            theme_mode = ThemeMode::from_i32(v);
        }
        if let Ok(v) = params.get_param_table_int(index, "track_display") {
            render.track_display = TrackDisplayMode::from_i32(v);
        }
        if let Ok(v) = params.get_param_table_int(index, "col_bg")
            && v >= 0
        {
            custom.bg = Some(v as u32);
        }
        if let Ok(v) = params.get_param_table_int(index, "col_panel")
            && v >= 0
        {
            custom.panel = Some(v as u32);
        }
        if let Ok(v) = params.get_param_table_int(index, "col_border")
            && v >= 0
        {
            custom.border = Some(v as u32);
        }
        if let Ok(v) = params.get_param_table_int(index, "col_text")
            && v >= 0
        {
            custom.text = Some(v as u32);
        }
        if let Ok(v) = params.get_param_table_int(index, "col_accent")
            && v >= 0
        {
            custom.accent = Some(v as u32);
        }
    }

    render.theme = Theme::resolve(theme_mode, bg_alpha, custom);
    (inspect, render)
}

#[aviutl2::plugin(ScriptModule)]
pub struct InspectorModule;

impl aviutl2::module::ScriptModule for InspectorModule {
    fn new(_info: aviutl2::AviUtl2Info) -> aviutl2::AnyResult<Self> {
        Ok(Self)
    }

    fn plugin_info(&self) -> aviutl2::module::ScriptModuleTable {
        aviutl2::module::ScriptModuleTable {
            information: "SettingPanel_Su script module".to_string(),
            functions: Self::functions(),
        }
    }
}

#[aviutl2::module::functions]
impl InspectorModule {
    #[direct]
    fn render_panel(&self, params: &mut ScriptModuleCallHandle) {
        let layer = params.get_param_int(0).unwrap_or(1);
        let scene_frame = params.get_param_float(1).unwrap_or(0.0);
        let frame_s = params.get_param_int(2).unwrap_or(-1);
        let obj_id = params.get_param_float(3).unwrap_or(0.0) as i64;
        let self_effect_id = params.get_param_float(4).unwrap_or(0.0) as i64;
        let (mut inspect_opts, render_opts) = parse_opts(params, 5);
        inspect_opts.stop_at_effect_id = self_effect_id;

        let Some(snapshot) = inspect_object(
            params.read_section(),
            layer,
            scene_frame,
            frame_s,
            obj_id,
            &inspect_opts,
        ) else {
            params.push_result_int(0);
            params.push_result_int(0);
            params.push_result_int(0);
            return;
        };

        if snapshot.cards.is_empty() {
            params.push_result_int(0);
            params.push_result_int(0);
            params.push_result_int(0);
            return;
        }

        match render_snapshot(&snapshot, &render_opts) {
            Ok(rendered) => {
                let token = store_panel(rendered.width, rendered.height, rendered.bgra);
                params.push_result_int(rendered.width as i32);
                params.push_result_int(rendered.height as i32);
                params.push_result_int(token);
            }
            Err(err) => {
                aviutl2::tracing::error!("SettingPanel_Su render_panel failed: {err:#}");
                let _ = params.set_error(&format!("SettingPanel_Su: {err}"));
            }
        }
    }

    #[direct]
    fn blit_panel(&self, params: &mut ScriptModuleCallHandle) {
        let token = params.get_param_int(0).unwrap_or(0);
        let dst_ptr = params.get_param_data::<u8>(1).unwrap_or(std::ptr::null_mut());
        let width = params.get_param_int(2).unwrap_or(0);
        let height = params.get_param_int(3).unwrap_or(0);

        if token <= 0 || dst_ptr.is_null() || width <= 0 || height <= 0 {
            params.push_result_boolean(false);
            return;
        }
        let Some(panel) = take_panel(token) else {
            params.push_result_boolean(false);
            return;
        };
        if panel.width != width || panel.height != height {
            params.push_result_boolean(false);
            return;
        }
        let expected = (width as usize).saturating_mul(height as usize).saturating_mul(4);
        if panel.bgra.len() != expected {
            params.push_result_boolean(false);
            return;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(panel.bgra.as_ptr(), dst_ptr, expected);
        }
        params.push_result_boolean(true);
    }

    #[direct]
    fn discard_panel(&self, params: &mut ScriptModuleCallHandle) {
        let token = params.get_param_int(0).unwrap_or(0);
        let removed = token > 0 && take_panel(token).is_some();
        params.push_result_boolean(removed);
    }

    #[direct]
    fn get_effect_names(&self, params: &mut ScriptModuleCallHandle) {
        let layer = params.get_param_int(0).unwrap_or(1);
        let scene_frame = params.get_param_float(1).unwrap_or(0.0);
        let frame_s = params.get_param_int(2).unwrap_or(-1);
        let obj_id = params.get_param_float(3).unwrap_or(0.0) as i64;
        let names = get_effect_names(params.read_section(), layer, scene_frame, frame_s, obj_id);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let _ = params.push_result_array_str(&refs);
    }

    #[direct]
    fn inspect_json(&self, params: &mut ScriptModuleCallHandle) {
        let layer = params.get_param_int(0).unwrap_or(1);
        let scene_frame = params.get_param_float(1).unwrap_or(0.0);
        let frame_s = params.get_param_int(2).unwrap_or(-1);
        let obj_id = params.get_param_float(3).unwrap_or(0.0) as i64;
        let self_effect_id = params.get_param_float(4).unwrap_or(0.0) as i64;
        let (mut inspect_opts, _) = parse_opts(params, 5);
        inspect_opts.stop_at_effect_id = self_effect_id;

        let snapshot = inspect_object(
            params.read_section(),
            layer,
            scene_frame,
            frame_s,
            obj_id,
            &inspect_opts,
        );
        let json = serde_json::to_string(&snapshot).unwrap_or_else(|_| "null".to_string());
        let _ = params.push_result_str(&json);
    }
}
