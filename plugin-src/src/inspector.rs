use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use aviutl2::generic::{
    EffectItemInfo, EffectItemType, EffectType, ObjectFlagType, ObjectHandle, ReadSection,
};
use serde::Serialize;

#[derive(Debug, Clone, Default)]
struct EffectCatalog {
    types: HashMap<String, EffectType>,
    items: HashMap<String, Vec<EffectItemInfo>>,
}

static EFFECT_CATALOG: LazyLock<RwLock<EffectCatalog>> =
    LazyLock::new(|| RwLock::new(EffectCatalog::default()));

pub fn clear_effect_catalog() {
    if let Ok(mut cat) = EFFECT_CATALOG.write() {
        *cat = EffectCatalog::default();
    }
}

pub fn preload_effect_catalog() {
    if !crate::plugin::EDIT_HANDLE.is_ready() {
        return;
    }
    let mut cat = EffectCatalog::default();
    let effects = crate::plugin::EDIT_HANDLE.get_effects();
    for eff in effects {
        cat.types.insert(eff.name.clone(), eff.effect_type);
        if let Ok(items) = crate::plugin::EDIT_HANDLE.get_effect_items(&eff.name) {
            cat.items.insert(eff.name, items);
        }
    }
    if let Ok(mut guard) = EFFECT_CATALOG.write() {
        *guard = cat;
    }
}

fn lookup_effect_type(effect_name: &str) -> Option<EffectType> {
    if let Ok(guard) = EFFECT_CATALOG.read()
        && let Some(t) = guard.types.get(effect_name).copied()
    {
        return Some(t);
    }
    if crate::plugin::EDIT_HANDLE.is_ready() {
        let effects = crate::plugin::EDIT_HANDLE.get_effects();
        let mut found = None;
        if let Ok(mut guard) = EFFECT_CATALOG.write() {
            for eff in effects {
                if eff.name == effect_name {
                    found = Some(eff.effect_type);
                }
                guard.types.insert(eff.name, eff.effect_type);
            }
        }
        return found;
    }
    None
}

fn lookup_effect_items(effect_name: &str) -> Option<Vec<EffectItemInfo>> {
    if let Ok(guard) = EFFECT_CATALOG.read()
        && let Some(items) = guard.items.get(effect_name).cloned()
    {
        return Some(items);
    }
    if crate::plugin::EDIT_HANDLE.is_ready()
        && let Ok(items) = crate::plugin::EDIT_HANDLE.get_effect_items(effect_name)
    {
        if let Ok(mut guard) = EFFECT_CATALOG.write() {
            guard.items.insert(effect_name.to_string(), items.clone());
        }
        return Some(items);
    }
    None
}

fn fallback_effect_type(effect_name: &str, idx: usize, total: usize) -> EffectType {
    match effect_name {
        "標準描画"
        | "映像再生"
        | "基本出力"
        | "拡張描画"
        | "パーティクル出力"
        | "パーティクル出力(カメラ制御)"
        | "音声再生" => EffectType::Output,
        _ if idx == 0 && total > 1 => EffectType::Input,
        _ => EffectType::Filter,
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ObjectFlags {
    pub enable_group: bool,
    pub enable_camera: bool,
    pub clipping_object: bool,
    pub clipping_upper_object: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ObjectSnapshot {
    pub object_id: i64,
    pub layer: usize,
    pub frame_start: usize,
    pub frame_end: usize,
    pub scene_frame: f64,
    pub section_count: usize,
    pub current_section: usize,
    pub section_frames: Vec<usize>,
    pub flags: ObjectFlags,
    pub cards: Vec<EffectCard>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectCard {
    pub title: String,
    pub effect_names: Vec<String>,
    pub effect_ids: Vec<i64>,
    pub enabled: bool,
    pub locked: bool,
    pub is_io_merged: bool,
    pub is_object_base: bool,
    pub rows: Vec<UiRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UiRow {
    GroupHeader {
        label: String,
    },
    Separator {
        label: String,
    },
    Track {
        label: String,
        value: f64,
        formatted: String,
        norm_pos: f32,
        has_motion: bool,
        motion_mode: Option<String>,
        timecontrol: bool,
        twopoint: bool,
        start_value: f64,
        end_value: f64,
        start_formatted: String,
        end_formatted: String,
        start_norm_pos: f32,
        end_norm_pos: f32,
        min: f64,
        max: f64,
    },
    Check {
        label: String,
        checked: bool,
    },
    Select {
        label: String,
        value: String,
    },
    Color {
        label: String,
        hex: String,
        rgba: Option<[u8; 4]>,
    },
    Text {
        label: String,
        value: String,
        multiline: bool,
    },
}

#[derive(Debug, Clone)]
pub struct InspectOptions {
    pub effect_index: usize,
    pub effect_filter: String,
    pub show_io: bool,
    pub merge_io: bool,
    pub show_disabled: bool,
    /// 非ゼロのとき、この effect_id を含むカード以降（自身とそれより下のフィルタ）を切り捨てる。
    pub stop_at_effect_id: i64,
}

impl Default for InspectOptions {
    fn default() -> Self {
        Self {
            effect_index: 0,
            effect_filter: String::new(),
            show_io: true,
            merge_io: true,
            show_disabled: true,
            stop_at_effect_id: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AliasSection {
    pub name: String,
    pub items: Vec<(String, String)>,
}

impl AliasSection {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.items
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// エイリアス文字列（[Object.0], [Object.1], ...）をセクション順にパースする。
pub fn parse_object_alias(alias: &str) -> Vec<AliasSection> {
    let mut sections = Vec::new();
    let mut current: Option<AliasSection> = None;

    for raw_line in alias.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(sec) = current.take()
                && !sec.name.is_empty()
            {
                sections.push(sec);
            }
            let header = &line[1..line.len() - 1];
            if header.starts_with("Object.") {
                current = Some(AliasSection {
                    name: String::new(),
                    items: Vec::new(),
                });
            }
            continue;
        }
        let Some(ref mut sec) = current else {
            continue;
        };
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        if key == "effect.name" {
            sec.name = val.to_string();
        } else {
            sec.items.push((key.to_string(), val.to_string()));
        }
    }
    if let Some(sec) = current
        && !sec.name.is_empty()
    {
        sections.push(sec);
    }
    sections
}

/// トラックバーのエイリアス文字列先頭からキーフレーム数値配列を抽出する。
/// 例: "100.0,20.0,80.0,0.0,直線移動(時間制御),0" -> [100.0, 20.0, 80.0, 0.0]
pub fn parse_track_keyframes(raw: &str) -> Vec<f64> {
    let mut vals = Vec::new();
    for tok in raw.split(',') {
        let s = tok.trim();
        if s.is_empty() {
            break;
        }
        match s.parse::<f64>() {
            Ok(v) if v.is_finite() => vals.push(v),
            _ => break,
        }
    }
    vals
}

/// 現在フレームが属する中間点区間インデックスと始端/終端フレームを返す。
pub fn resolve_active_section(
    section_frames: &[usize],
    frame_end: usize,
    scene_frame: f64,
) -> (usize, usize, usize) {
    if section_frames.is_empty() {
        return (0, 0, frame_end);
    }
    let f = scene_frame.floor().max(0.0) as usize;
    let last_idx = section_frames.len() - 1;
    let mut sec_idx = 0usize;
    for (i, &start) in section_frames.iter().enumerate() {
        if f >= start {
            sec_idx = i;
        } else {
            break;
        }
    }
    let sec_start = section_frames[sec_idx];
    let sec_end = if sec_idx < last_idx {
        section_frames[sec_idx + 1]
    } else {
        frame_end
    };
    (sec_idx, sec_start, sec_end)
}

/// キーフレーム配列・中間点無視フラグ・現在区間から始点/終点値を選択する。
pub fn select_section_endpoints(
    kfs: &[f64],
    twopoint: bool,
    current_section: usize,
) -> Option<(f64, f64)> {
    if kfs.len() < 2 {
        return None;
    }
    if twopoint || kfs.len() == 2 {
        Some((kfs[0], *kfs.last()?))
    } else {
        let s = current_section.min(kfs.len() - 2);
        Some((kfs[s], kfs[s + 1]))
    }
}

/// 同名エフェクト重複時に未使用のエイリアスセクションを順に割り当てる。
fn match_alias_section<'a>(
    alias_sections: &'a [AliasSection],
    used: &mut [bool],
    idx: usize,
    name: &str,
) -> Option<&'a AliasSection> {
    if idx < alias_sections.len() && !used[idx] && alias_sections[idx].name == name {
        used[idx] = true;
        return Some(&alias_sections[idx]);
    }
    let (found_idx, sec) = alias_sections
        .iter()
        .enumerate()
        .find(|(i, s)| !used[*i] && s.name == name)?;
    used[found_idx] = true;
    Some(sec)
}

#[derive(Debug, Clone, Copy)]
struct SectionContext {
    current_section: usize,
    sec_start: usize,
    sec_end: usize,
}

fn build_track_row(
    read_section: &ReadSection,
    eff: aviutl2::generic::EffectHandle,
    effect_name: &str,
    item_name: &str,
    raw_str: Option<&str>,
    val: f64,
    sec: SectionContext,
) -> UiRow {
    let track_info = read_section.get_effect_track_info(eff, item_name).ok();
    let motion_mode = track_info.as_ref().and_then(|i| i.mode.clone());
    let has_motion = motion_mode.is_some();
    let timecontrol = track_info.as_ref().is_some_and(|i| i.timecontrol)
        || motion_mode
            .as_deref()
            .is_some_and(|m| m.contains("時間制御"));
    let twopoint = track_info.as_ref().is_some_and(|i| i.twopoint);

    let (start_value, end_value) = if has_motion {
        let kfs = raw_str.map(parse_track_keyframes).unwrap_or_default();
        if let Some(pair) = select_section_endpoints(&kfs, twopoint, sec.current_section) {
            pair
        } else {
            let sv = read_section
                .get_effect_track_value(eff, item_name, sec.sec_start as f64)
                .unwrap_or(val);
            let ev = read_section
                .get_effect_track_value(eff, item_name, sec.sec_end as f64)
                .unwrap_or(val);
            (sv, ev)
        }
    } else {
        (val, val)
    };

    let decimals = decimal_places_from_alias(raw_str);
    let formatted = format_track_value(val, decimals);
    let start_formatted = format_track_value(start_value, decimals);
    let end_formatted = format_track_value(end_value, decimals);
    let (min, max) =
        crate::ranges::resolve_range_bounds(effect_name, item_name, &[val, start_value, end_value]);
    let norm_pos = crate::ranges::normalize(val, min, max);
    let start_norm_pos = crate::ranges::normalize(start_value, min, max);
    let end_norm_pos = crate::ranges::normalize(end_value, min, max);

    UiRow::Track {
        label: item_name.to_string(),
        value: val,
        formatted,
        norm_pos,
        has_motion,
        motion_mode,
        timecontrol,
        twopoint,
        start_value,
        end_value,
        start_formatted,
        end_formatted,
        start_norm_pos,
        end_norm_pos,
        min,
        max,
    }
}

/// エイリアス文字列のトラックバー値（例: "100.000", "0,0.5,直線移動"）から最大小数点桁数を取得する。
pub fn decimal_places_from_alias(raw: Option<&str>) -> usize {
    let Some(raw) = raw else {
        return 2;
    };
    let mut max_decimals = 0usize;
    for tok in raw.split(',') {
        let s = tok.trim();
        if s.is_empty() {
            break;
        }
        match s.parse::<f64>() {
            Ok(v) if v.is_finite() => {
                if let Some((_, frac)) = s.split_once('.') {
                    let count = frac.chars().take_while(|c| c.is_ascii_digit()).count();
                    max_decimals = max_decimals.max(count);
                }
            }
            _ => break,
        }
    }
    max_decimals
}

pub fn format_track_value(value: f64, decimals: usize) -> String {
    let d = decimals.min(6);
    let rounded = if d == 0 {
        let v = value.round();
        if v == 0.0 { 0.0 } else { v }
    } else {
        let p = 10f64.powi(d as i32);
        let v = (value * p).round() / p;
        if v == 0.0 { 0.0 } else { v }
    };
    format!("{rounded:.d$}")
}

/// エイリアスの色文字列（例: "ff00aa", "80ff00aa", ""）をパースする。
pub fn parse_color_hex(raw: &str) -> (String, Option<[u8; 4]>) {
    let s = raw.trim().trim_start_matches('#').trim_start_matches("0x");
    if s.is_empty() {
        return ("(未指定)".to_string(), None);
    }
    if s.len() == 6
        && let Ok(v) = u32::from_str_radix(s, 16)
    {
        let r = ((v >> 16) & 0xFF) as u8;
        let g = ((v >> 8) & 0xFF) as u8;
        let b = (v & 0xFF) as u8;
        return (format!("#{}", s.to_ascii_lowercase()), Some([r, g, b, 255]));
    }
    if s.len() == 8
        && let Ok(v) = u32::from_str_radix(s, 16)
    {
        let a = ((v >> 24) & 0xFF) as u8;
        let r = ((v >> 16) & 0xFF) as u8;
        let g = ((v >> 8) & 0xFF) as u8;
        let b = (v & 0xFF) as u8;
        return (format!("#{}", s.to_ascii_lowercase()), Some([r, g, b, a]));
    }
    (raw.to_string(), None)
}

fn unescape_alias_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn display_filename(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return "(未指定)".to_string();
    }
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

pub fn find_object_at_frame(
    read_section: &ReadSection,
    layer_1based: i32,
    scene_frame: f64,
    hint_frame_s: i32,
    hint_obj_id: i64,
) -> Option<(ObjectHandle, usize, usize)> {
    if layer_1based < 1 {
        return None;
    }
    let layer_0 = (layer_1based - 1) as usize;
    let target_f = scene_frame.floor().max(0.0) as usize;

    // 1. .anm2 等から開始フレーム / obj.id ヒントがある場合
    if hint_frame_s >= 0 || hint_obj_id > 0 {
        let search_start = if hint_frame_s >= 0 {
            hint_frame_s as usize
        } else {
            0
        };
        if let Ok(Some(handle)) = read_section.find_object_after(layer_0, search_start)
            && let Ok(lf) = read_section.get_object_layer_frame(handle)
        {
            let id_match = hint_obj_id > 0
                && read_section
                    .get_object_id(handle)
                    .ok()
                    .is_some_and(|id| id == hint_obj_id);
            let span_match = hint_frame_s >= 0 && lf.start == hint_frame_s as usize;
            if id_match || span_match {
                return Some((handle, lf.start, lf.end));
            }
        }
        // ヒントのフレームに別のオブジェクトが返った場合は先頭から ID 照合
        if hint_obj_id > 0 {
            let mut cursor = 0usize;
            for _ in 0..4096 {
                let Ok(Some(handle)) = read_section.find_object_after(layer_0, cursor) else {
                    break;
                };
                let Ok(lf) = read_section.get_object_layer_frame(handle) else {
                    break;
                };
                if read_section
                    .get_object_id(handle)
                    .ok()
                    .is_some_and(|id| id == hint_obj_id)
                {
                    return Some((handle, lf.start, lf.end));
                }
                cursor = lf.end.saturating_add(1);
            }
        }
    }

    // 2. レイヤー上の現在フレームを跨ぐオブジェクトを探す
    if let Ok(Some(handle)) = read_section.find_object_after(layer_0, target_f)
        && let Ok(lf) = read_section.get_object_layer_frame(handle)
        && lf.start <= target_f
        && target_f <= lf.end
    {
        return Some((handle, lf.start, lf.end));
    }

    let mut cursor = 0usize;
    for _ in 0..4096 {
        let Ok(Some(handle)) = read_section.find_object_after(layer_0, cursor) else {
            break;
        };
        let Ok(lf) = read_section.get_object_layer_frame(handle) else {
            break;
        };
        if lf.start <= target_f && target_f <= lf.end {
            return Some((handle, lf.start, lf.end));
        }
        if lf.start > target_f {
            break;
        }
        cursor = lf.end.saturating_add(1);
    }
    None
}

pub fn get_effect_names(
    read_section: &ReadSection,
    layer_1based: i32,
    scene_frame: f64,
    hint_frame_s: i32,
    hint_obj_id: i64,
) -> Vec<String> {
    let Some((obj_handle, _, _)) =
        find_object_at_frame(read_section, layer_1based, scene_frame, hint_frame_s, hint_obj_id)
    else {
        return Vec::new();
    };
    let Ok(effects) = read_section.get_effects(obj_handle) else {
        return Vec::new();
    };
    effects
        .into_iter()
        .filter_map(|e| read_section.get_effect_name(e).ok())
        .collect()
}

pub fn inspect_object(
    read_section: &ReadSection,
    layer_1based: i32,
    scene_frame: f64,
    hint_frame_s: i32,
    hint_obj_id: i64,
    opts: &InspectOptions,
) -> Option<ObjectSnapshot> {
    let (obj_handle, frame_start, frame_end) =
        find_object_at_frame(read_section, layer_1based, scene_frame, hint_frame_s, hint_obj_id)?;
    let object_id = read_section.get_object_id(obj_handle).unwrap_or(0);
    let flags = ObjectFlags {
        enable_group: read_section
            .get_object_flag(obj_handle, ObjectFlagType::EnableGroup)
            .unwrap_or(false),
        enable_camera: read_section
            .get_object_flag(obj_handle, ObjectFlagType::EnableCamera)
            .unwrap_or(false),
        clipping_object: read_section
            .get_object_flag(obj_handle, ObjectFlagType::ClippingObject)
            .unwrap_or(false),
        clipping_upper_object: read_section
            .get_object_flag(obj_handle, ObjectFlagType::ClippingUpperObject)
            .unwrap_or(false),
    };

    let alias_sections = read_section
        .get_object_alias(obj_handle)
        .ok()
        .map(|s| parse_object_alias(&s))
        .unwrap_or_default();

    let mut section_frames = read_section
        .get_object_section_frames(obj_handle)
        .unwrap_or_default();
    if section_frames.is_empty() {
        section_frames.push(frame_start);
    }
    let section_count = section_frames.len();
    let (current_section, sec_start, sec_end) =
        resolve_active_section(&section_frames, frame_end, scene_frame);
    let sec_ctx = SectionContext {
        current_section,
        sec_start,
        sec_end,
    };

    let effects = read_section.get_effects(obj_handle).ok()?;
    let total = effects.len();
    let frame_usize = scene_frame.floor().max(0.0) as usize;
    // EDIT_SECTION::get_effect_track_value / get_effect_check_value はシーン絶対フレームを受け取る。

    struct RawEffect {
        name: String,
        effect_id: i64,
        effect_type: EffectType,
        enabled: bool,
        locked: bool,
        rows: Vec<UiRow>,
    }

    let mut raw_effects = Vec::with_capacity(total);
    let mut used_alias = vec![false; alias_sections.len()];
    for (idx, eff) in effects.into_iter().enumerate() {
        let name = match read_section.get_effect_name(eff) {
            Ok(n) => n,
            Err(_) => continue,
        };
        let effect_id = read_section.get_effect_id(eff).unwrap_or(0);
        let enabled = read_section.get_effect_enable(eff).unwrap_or(true);
        let locked = read_section.get_effect_lock(eff).unwrap_or(false);
        let effect_type = lookup_effect_type(&name)
            .unwrap_or_else(|| fallback_effect_type(&name, idx, total));
        let alias = match_alias_section(&alias_sections, &mut used_alias, idx, &name);
        let rows = build_effect_rows(
            read_section,
            eff,
            &name,
            alias,
            scene_frame,
            frame_usize,
            sec_ctx,
        );
        raw_effects.push(RawEffect {
            name,
            effect_id,
            effect_type,
            enabled,
            locked,
            rows,
        });
    }

    let mut cards = Vec::new();
    let input_idx = raw_effects
        .iter()
        .position(|e| e.effect_type == EffectType::Input);
    let output_idx = raw_effects
        .iter()
        .rposition(|e| e.effect_type == EffectType::Output);

    if opts.show_io && opts.merge_io && let (Some(i_idx), Some(o_idx)) = (input_idx, output_idx)
        && i_idx != o_idx
    {
        let input = &raw_effects[i_idx];
        let output = &raw_effects[o_idx];
        let mut rows = Vec::new();
        if !output.rows.is_empty() {
            if !matches!(output.rows.first(), Some(UiRow::GroupHeader { .. })) {
                let grp_label = if output.name.contains("音声") {
                    "音声"
                } else {
                    "描画"
                };
                rows.push(UiRow::GroupHeader {
                    label: grp_label.to_string(),
                });
            }
            rows.extend(output.rows.clone());
        }
        if !input.rows.is_empty() {
            if !matches!(input.rows.first(), Some(UiRow::GroupHeader { .. })) {
                rows.push(UiRow::GroupHeader {
                    label: input.name.clone(),
                });
            }
            rows.extend(input.rows.clone());
        }
        cards.push(EffectCard {
            title: format!("{} [{}]", input.name, output.name),
            effect_names: vec![input.name.clone(), output.name.clone()],
            effect_ids: vec![input.effect_id, output.effect_id],
            enabled: input.enabled && output.enabled,
            locked: input.locked || output.locked,
            is_io_merged: true,
            is_object_base: true,
            rows,
        });
        for (idx, eff) in raw_effects.into_iter().enumerate() {
            if idx == i_idx || idx == o_idx {
                continue;
            }
            cards.push(EffectCard {
                title: eff.name.clone(),
                effect_names: vec![eff.name],
                effect_ids: vec![eff.effect_id],
                enabled: eff.enabled,
                locked: eff.locked,
                is_io_merged: false,
                is_object_base: false,
                rows: eff.rows,
            });
        }
    } else {
        for eff in raw_effects {
            if !opts.show_io
                && matches!(eff.effect_type, EffectType::Input | EffectType::Output)
            {
                continue;
            }
            let is_object_base = eff.effect_type == EffectType::Input;
            cards.push(EffectCard {
                title: eff.name.clone(),
                effect_names: vec![eff.name],
                effect_ids: vec![eff.effect_id],
                enabled: eff.enabled,
                locked: eff.locked,
                is_io_merged: false,
                is_object_base,
                rows: eff.rows,
            });
        }
    }

    // 適用位置より上のみ表示（.anm2 自身とそれより下のフィルタを先に切り捨てる）
    truncate_cards_above_effect(&mut cards, opts.stop_at_effect_id);
    // 絞り込み
    if !opts.show_disabled {
        cards.retain(|c| c.enabled);
    }
    let filters: Vec<String> = opts
        .effect_filter
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if !filters.is_empty() {
        cards.retain(|c| {
            let title_l = c.title.to_ascii_lowercase();
            filters.iter().any(|f| {
                title_l.contains(f)
                    || c.effect_names
                        .iter()
                        .any(|n| n.to_ascii_lowercase().contains(f))
            })
        });
    }
    if opts.effect_index > 0 {
        let idx = opts.effect_index - 1;
        cards = cards.into_iter().nth(idx).into_iter().collect();
    }

    Some(ObjectSnapshot {
        object_id,
        layer: layer_1based as usize,
        frame_start,
        frame_end,
        scene_frame,
        section_count,
        current_section,
        section_frames,
        flags,
        cards,
    })
}

fn build_effect_rows(
    read_section: &ReadSection,
    eff: aviutl2::generic::EffectHandle,
    effect_name: &str,
    alias: Option<&AliasSection>,
    scene_frame: f64,
    scene_frame_usize: usize,
    sec: SectionContext,
) -> Vec<UiRow> {
    let Some(items_meta) = lookup_effect_items(effect_name) else {
        return build_rows_from_alias(
            read_section,
            eff,
            effect_name,
            alias,
            scene_frame,
            scene_frame_usize,
            sec,
        );
    };

    let mut rows = Vec::new();
    for item in items_meta {
        match item.item_type {
            EffectItemType::Data | EffectItemType::NumberGroup => continue,
            EffectItemType::Group => {
                if !item.name.trim().is_empty() {
                    rows.push(UiRow::GroupHeader {
                        label: item.name.clone(),
                    });
                }
            }
            EffectItemType::Separator => {
                rows.push(UiRow::Separator {
                    label: item.name.clone(),
                });
            }
            EffectItemType::Number => {
                let raw_str = read_section
                    .get_effect_item_value(eff, &item.name)
                    .ok()
                    .or_else(|| alias.and_then(|a| a.get(&item.name)).map(str::to_string));
                let val = read_section
                    .get_effect_track_value(eff, &item.name, scene_frame)
                    .ok()
                    .or_else(|| {
                        raw_str
                            .as_deref()
                            .and_then(|r| r.split(',').next())
                            .and_then(|s| s.trim().parse::<f64>().ok())
                    });
                let Some(val) = val else {
                    continue;
                };
                rows.push(build_track_row(
                    read_section,
                    eff,
                    effect_name,
                    &item.name,
                    raw_str.as_deref(),
                    val,
                    sec,
                ));
            }
            EffectItemType::Check => {
                let checked = read_section
                    .get_effect_check_value(eff, &item.name, scene_frame_usize)
                    .ok()
                    .or_else(|| {
                        alias
                            .and_then(|a| a.get(&item.name))
                            .map(|v| matches!(v.trim(), "1" | "true"))
                    });
                let Some(checked) = checked else {
                    continue;
                };
                rows.push(UiRow::Check {
                    label: item.name,
                    checked,
                });
            }
            EffectItemType::Color => {
                let raw = read_section
                    .get_effect_item_value(eff, &item.name)
                    .ok()
                    .or_else(|| alias.and_then(|a| a.get(&item.name)).map(str::to_string));
                let Some(raw) = raw else {
                    continue;
                };
                let (hex, rgba) = parse_color_hex(&raw);
                rows.push(UiRow::Color {
                    label: item.name,
                    hex,
                    rgba,
                });
            }
            EffectItemType::Select
            | EffectItemType::Combo
            | EffectItemType::Font
            | EffectItemType::Figure
            | EffectItemType::Scene
            | EffectItemType::Mask => {
                let raw = read_section
                    .get_effect_item_value(eff, &item.name)
                    .ok()
                    .or_else(|| alias.and_then(|a| a.get(&item.name)).map(str::to_string));
                let Some(raw) = raw else {
                    continue;
                };
                let value = if raw.is_empty() {
                    "(未指定)".to_string()
                } else {
                    raw
                };
                rows.push(UiRow::Select {
                    label: item.name,
                    value,
                });
            }
            EffectItemType::File | EffectItemType::Folder => {
                let raw = read_section
                    .get_effect_item_value(eff, &item.name)
                    .ok()
                    .or_else(|| alias.and_then(|a| a.get(&item.name)).map(str::to_string));
                let Some(raw) = raw else {
                    continue;
                };
                rows.push(UiRow::Text {
                    label: item.name,
                    value: display_filename(&raw),
                    multiline: false,
                });
            }
            EffectItemType::Text => {
                let raw = read_section
                    .get_effect_item_value(eff, &item.name)
                    .ok()
                    .or_else(|| alias.and_then(|a| a.get(&item.name)).map(str::to_string));
                let Some(raw) = raw else {
                    continue;
                };
                rows.push(UiRow::Text {
                    label: item.name,
                    value: unescape_alias_text(&raw),
                    multiline: true,
                });
            }
            EffectItemType::String | EffectItemType::Integer | EffectItemType::Range => {
                let raw = read_section
                    .get_effect_item_value(eff, &item.name)
                    .ok()
                    .or_else(|| alias.and_then(|a| a.get(&item.name)).map(str::to_string));
                let Some(raw) = raw else {
                    continue;
                };
                rows.push(UiRow::Text {
                    label: item.name,
                    value: unescape_alias_text(&raw),
                    multiline: false,
                });
            }
        }
    }

    // グループ見出しだけの空セクションを末尾に残さないよう軽く整える
    prune_empty_trailing_groups(&mut rows);
    rows
}

fn build_rows_from_alias(
    read_section: &ReadSection,
    eff: aviutl2::generic::EffectHandle,
    effect_name: &str,
    alias: Option<&AliasSection>,
    scene_frame: f64,
    scene_frame_usize: usize,
    sec: SectionContext,
) -> Vec<UiRow> {
    let Some(alias) = alias else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (key, raw_val) in &alias.items {
        if key.starts_with("Group") {
            continue;
        }
        if let Ok(val) = read_section.get_effect_track_value(eff, key, scene_frame) {
            let live_raw = read_section.get_effect_item_value(eff, key).ok();
            let raw_str = live_raw.as_deref().unwrap_or(raw_val.as_str());
            rows.push(build_track_row(
                read_section,
                eff,
                effect_name,
                key,
                Some(raw_str),
                val,
                sec,
            ));
        } else if let Ok(checked) = read_section.get_effect_check_value(eff, key, scene_frame_usize) {
            rows.push(UiRow::Check {
                label: key.clone(),
                checked,
            });
        } else {
            let val = unescape_alias_text(raw_val);
            rows.push(UiRow::Text {
                label: key.clone(),
                value: val,
                multiline: raw_val.contains('\n'),
            });
        }
    }
    rows
}

fn prune_empty_trailing_groups(rows: &mut Vec<UiRow>) {
    while matches!(rows.last(), Some(UiRow::GroupHeader { .. })) {
        rows.pop();
    }
}

pub fn truncate_cards_above_effect(cards: &mut Vec<EffectCard>, stop_at_effect_id: i64) {
    if stop_at_effect_id == 0 {
        return;
    }
    if let Some(pos) = cards
        .iter()
        .position(|c| c.effect_ids.contains(&stop_at_effect_id))
    {
        cards.truncate(pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_alias_and_decimal_places() {
        let alias = r#"[Object]
frame=0,100
[Object.0]
effect.name=フレームバッファ
アルファチャンネルを維持=1
フレームバッファをクリア=0
[Object.1]
effect.name=基本出力
X=0
Y=0
拡大率=100.000
透明度=0.00,100.00,直線移動
合成モード=通常
"#;
        let secs = parse_object_alias(alias);
        assert_eq!(secs.len(), 2);
        assert_eq!(secs[0].name, "フレームバッファ");
        assert_eq!(secs[1].name, "基本出力");
        assert_eq!(decimal_places_from_alias(secs[1].get("X")), 0);
        assert_eq!(decimal_places_from_alias(secs[1].get("拡大率")), 3);
        assert_eq!(decimal_places_from_alias(secs[1].get("透明度")), 2);
        assert_eq!(decimal_places_from_alias(Some("0,0.5,直線移動")), 1);
        assert_eq!(decimal_places_from_alias(Some("10.25,20,直線移動")), 2);
        assert_eq!(decimal_places_from_alias(Some("0,50,100,直線移動(時間制御),0")), 0);
        assert_eq!(format_track_value(-0.0001, 2), "0.00");
        assert_eq!(format_track_value(100.0, 3), "100.000");
    }

    #[test]
    fn parses_color_hex_values() {
        assert_eq!(parse_color_hex("ff8800"), ("#ff8800".into(), Some([255, 136, 0, 255])));
        assert_eq!(parse_color_hex(""), ("(未指定)".into(), None));
    }

    #[test]
    fn truncates_cards_above_stop_effect_id() {
        let mk = |title: &str, ids: Vec<i64>| EffectCard {
            title: title.to_string(),
            effect_names: vec![title.to_string()],
            effect_ids: ids,
            enabled: true,
            locked: false,
            is_io_merged: false,
            is_object_base: false,
            rows: Vec::new(),
        };
        let mut cards = vec![
            mk("図形 [標準描画]", vec![1, 2]),
            mk("ぼかし", vec![3]),
            mk("SettingPanel_Su", vec![4]),
            mk("色調補正", vec![5]),
            mk("単色化", vec![6]),
        ];
        truncate_cards_above_effect(&mut cards, 4);
        let titles: Vec<&str> = cards.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["図形 [標準描画]", "ぼかし"]);
    }

    #[test]
    fn parses_track_keyframes_single_and_midpoint() {
        assert_eq!(parse_track_keyframes("42.5"), vec![42.5]);
        assert_eq!(
            parse_track_keyframes("100.0,0.0,直線移動(時間制御),0"),
            vec![100.0, 0.0]
        );
        assert_eq!(
            parse_track_keyframes("100.0,20.0,80.0,0.0,直線移動(時間制御),0"),
            vec![100.0, 20.0, 80.0, 0.0]
        );
        assert_eq!(
            parse_track_keyframes("-10.5,25.0,補間移動,12,34"),
            vec![-10.5, 25.0]
        );
    }

    #[test]
    fn resolves_active_section_across_midpoints() {
        let frames = [10usize, 40, 70];
        assert_eq!(resolve_active_section(&frames, 100, 10.0), (0, 10, 40));
        assert_eq!(resolve_active_section(&frames, 100, 39.0), (0, 10, 40));
        assert_eq!(resolve_active_section(&frames, 100, 40.0), (1, 40, 70));
        assert_eq!(resolve_active_section(&frames, 100, 69.0), (1, 40, 70));
        assert_eq!(resolve_active_section(&frames, 100, 70.0), (2, 70, 100));
        assert_eq!(resolve_active_section(&frames, 100, 100.0), (2, 70, 100));
        // クランプ
        assert_eq!(resolve_active_section(&frames, 100, 0.0), (0, 10, 40));
        assert_eq!(resolve_active_section(&frames, 100, 150.0), (2, 70, 100));
    }

    #[test]
    fn selects_endpoints_with_and_without_twopoint() {
        let kfs = [0.0, 50.0, 100.0];
        assert_eq!(select_section_endpoints(&kfs, true, 0), Some((0.0, 100.0)));
        assert_eq!(select_section_endpoints(&kfs, true, 1), Some((0.0, 100.0)));
        assert_eq!(select_section_endpoints(&kfs, false, 0), Some((0.0, 50.0)));
        assert_eq!(select_section_endpoints(&kfs, false, 1), Some((50.0, 100.0)));
        assert_eq!(select_section_endpoints(&[42.0], false, 0), None);
    }

    #[test]
    fn matches_duplicate_effect_aliases_without_reusing() {
        let secs = vec![
            AliasSection {
                name: "ぼかし".to_string(),
                items: vec![("範囲".to_string(), "10".to_string())],
            },
            AliasSection {
                name: "ぼかし".to_string(),
                items: vec![("範囲".to_string(), "80".to_string())],
            },
        ];
        let mut used = vec![false; secs.len()];
        // インデックスがずれた状態でも 1 件目 -> 2 件目の順に割り当てられる
        let first = match_alias_section(&secs, &mut used, 2, "ぼかし").unwrap();
        let second = match_alias_section(&secs, &mut used, 3, "ぼかし").unwrap();
        let third = match_alias_section(&secs, &mut used, 4, "ぼかし");
        assert_eq!(first.get("範囲"), Some("10"));
        assert_eq!(second.get("範囲"), Some("80"));
        assert!(third.is_none());
    }
}
