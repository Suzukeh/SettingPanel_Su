use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{LazyLock, RwLock};

type RangeMap = HashMap<(String, String), (f64, f64)>;

static SCRIPT_RANGES: LazyLock<RwLock<Option<RangeMap>>> = LazyLock::new(|| RwLock::new(None));

pub fn clear_script_cache() {
    if let Ok(mut guard) = SCRIPT_RANGES.write() {
        *guard = None;
    }
}

pub fn preload_script_ranges(script_root: &Path) {
    let map = scan_script_dir(script_root);
    if let Ok(mut guard) = SCRIPT_RANGES.write() {
        *guard = Some(map);
    }
}

fn ensure_script_ranges_loaded() -> bool {
    if let Ok(guard) = SCRIPT_RANGES.read()
        && guard.is_some()
    {
        return true;
    }
    if !crate::style::is_config_ready() {
        return false;
    }
    let Some(root) = std::panic::catch_unwind(|| aviutl2::config::app_data_path().join("Script"))
        .ok()
    else {
        return false;
    };
    let map = scan_script_dir(&root);
    if let Ok(mut guard) = SCRIPT_RANGES.write() {
        *guard = Some(map);
        return true;
    }
    false
}

pub fn normalize(value: f64, min: f64, max: f64) -> f32 {
    let span = max - min;
    if span.abs() <= f64::EPSILON || !value.is_finite() {
        0.5
    } else {
        ((value - min) / span).clamp(0.0, 1.0) as f32
    }
}

pub fn resolve_range_bounds(effect_name: &str, item_name: &str, samples: &[f64]) -> (f64, f64) {
    lookup_script_range(effect_name, item_name)
        .or_else(|| lookup_builtin_range(effect_name, item_name))
        .unwrap_or_else(|| {
            let mut max_abs = 0.0f64;
            let mut has_neg = false;
            for &s in samples {
                if s.is_finite() {
                    if s < 0.0 {
                        has_neg = true;
                    }
                    let a = s.abs();
                    if a > max_abs {
                        max_abs = a;
                    }
                }
            }
            let probe = if has_neg { -max_abs } else { max_abs };
            guess_range(probe)
        })
}

pub fn resolve_range(effect_name: &str, item_name: &str, value: f64) -> (f64, f64, f32) {
    let (min, max) = resolve_range_bounds(effect_name, item_name, &[value]);
    let norm = normalize(value, min, max);
    (min, max, norm)
}

fn lookup_script_range(effect_name: &str, item_name: &str) -> Option<(f64, f64)> {
    let loaded = SCRIPT_RANGES
        .read()
        .ok()
        .is_some_and(|guard| guard.is_some());
    if !loaded && !ensure_script_ranges_loaded() {
        return None;
    }
    let guard = SCRIPT_RANGES.read().ok()?;
    guard
        .as_ref()?
        .get(&(effect_name.to_string(), item_name.to_string()))
        .copied()
}

/// 標準エフェクトおよび頻出トラックバー項目のレンジ辞書。
fn lookup_builtin_range(effect_name: &str, item_name: &str) -> Option<(f64, f64)> {
    let range = match (effect_name, item_name) {
        // 基本描画・出力系（添付画像準拠）
        ("標準描画" | "映像再生" | "基本出力" | "拡張描画", "X" | "Y" | "Z") => (-2000.0, 2000.0),
        ("標準描画" | "映像再生" | "基本出力" | "拡張描画", "中心X" | "中心Y" | "中心Z") => {
            (-1000.0, 1000.0)
        }
        ("標準描画" | "映像再生" | "基本出力" | "拡張描画", "X軸回転" | "Y軸回転" | "Z軸回転") => {
            (-360.0, 360.0)
        }
        ("標準描画" | "映像再生" | "基本出力" | "拡張描画", "拡大率") => (0.0, 500.0),
        ("標準描画" | "映像再生" | "基本出力" | "拡張描画", "縦横比") => (-100.0, 100.0),
        ("標準描画" | "映像再生" | "基本出力" | "拡張描画", "透明度") => (0.0, 100.0),

        // フィルタ個別
        ("ぼかし", "範囲") => (0.0, 300.0),
        ("ぼかし", "縦横比") => (-100.0, 100.0),
        ("ぼかし", "光の強さ") => (0.0, 100.0),
        ("色調補正", "明るさ" | "コントラスト" | "彩度") => (0.0, 200.0),
        ("色調補正", "色相") => (-180.0, 180.0),
        ("色調補正", "輝度") => (0.0, 200.0),
        ("色調補正", "ガンマ") => (0.0, 500.0),
        ("グロー", "強さ") => (0.0, 100.0),
        ("グロー", "拡散") => (0.0, 500.0),
        ("グロー", "しきい値") => (0.0, 100.0),
        ("グロー", "ぼかし") => (0.0, 100.0),
        ("単色化", "強さ") => (0.0, 100.0),
        ("縁取り", "サイズ") => (0.0, 500.0),
        ("縁取り", "ぼかし") => (0.0, 100.0),
        ("ドロップシャドウ", "X" | "Y") => (-500.0, 500.0),
        ("ドロップシャドウ", "濃さ") => (0.0, 100.0),
        ("ドロップシャドウ", "拡散") => (0.0, 500.0),
        ("モザイク", "サイズ") => (1.0, 500.0),
        ("放射ブラー" | "方向ブラー" | "レンズブラー", "範囲") => (0.0, 100.0),
        ("方向ブラー", "角度") => (-360.0, 360.0),
        ("クリッピング", "上" | "下" | "左" | "右") => (0.0, 2000.0),
        ("リサイズ", "拡大率" | "X" | "Y") => (0.0, 500.0),
        ("テキスト", "サイズ") => (0.0, 500.0),
        ("テキスト", "字間" | "行間") => (-200.0, 200.0),
        ("テキスト", "表示速度") => (0.0, 100.0),
        ("図形", "サイズ") => (0.0, 2000.0),
        ("図形", "ライン幅") => (0.0, 4000.0),
        ("カメラ制御", "X" | "Y" | "Z" | "目標X" | "目標Y" | "目標Z") => (-2000.0, 2000.0),
        ("カメラ制御", "傾き") => (-360.0, 360.0),
        ("カメラ制御", "深度ぼけ") => (0.0, 100.0),
        ("カメラ制御", "視野角") => (-100.0, 100.0),
        ("音量調整" | "音声再生", "音量") => (0.0, 200.0),
        ("音量調整" | "音声再生", "左右") => (-100.0, 100.0),

        // 項目名ベースの汎用フォールバック
        (_, "X" | "Y" | "Z" | "中心X" | "中心Y" | "中心Z") => (-2000.0, 2000.0),
        (_, "X軸回転" | "Y軸回転" | "Z軸回転" | "回転" | "角度") => (-360.0, 360.0),
        (_, "透明度" | "不透明度" | "強さ" | "濃さ" | "割合") => (0.0, 100.0),
        (_, "縦横比" | "アスペクト比" | "左右") => (-100.0, 100.0),
        (_, "拡大率") => (0.0, 500.0),
        (_, "色相") => (-180.0, 180.0),
        (_, "明るさ" | "コントラスト" | "彩度" | "音量") => (0.0, 200.0),
        _ => return None,
    };
    Some(range)
}

fn guess_range(value: f64) -> (f64, f64) {
    if !value.is_finite() {
        return (0.0, 100.0);
    }
    let abs = value.abs();
    let nice = if abs <= 1.0 && value != 0.0 {
        1.0
    } else if abs <= 10.0 {
        10.0
    } else if abs <= 100.0 {
        100.0
    } else if abs <= 360.0 {
        360.0
    } else if abs <= 500.0 {
        500.0
    } else if abs <= 1000.0 {
        1000.0
    } else if abs <= 2000.0 {
        2000.0
    } else if abs <= 5000.0 {
        5000.0
    } else {
        (abs * 1.25).ceil()
    };
    if value < 0.0 {
        (-nice, nice)
    } else {
        (0.0, nice)
    }
}

pub fn scan_script_dir(root: &Path) -> RangeMap {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir(root) else {
        return map;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Ok(sub_entries) = fs::read_dir(&path) {
                for sub in sub_entries.flatten() {
                    let sub_path = sub.path();
                    if sub_path.is_file() {
                        parse_script_file(&sub_path, &mut map);
                    }
                }
            }
        } else if path.is_file() {
            parse_script_file(&path, &mut map);
        }
    }
    map
}

fn parse_script_file(path: &Path, out: &mut RangeMap) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "anm2" | "obj2" | "cam2" | "scn2") {
        return;
    }
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    parse_script_source(stem, &content, out);
}

pub fn parse_script_source(file_stem: &str, content: &str, out: &mut RangeMap) {
    let is_multi = file_stem.starts_with('@');
    let base_name = file_stem.strip_prefix('@').unwrap_or(file_stem);
    let mut current_effect = if is_multi {
        String::new()
    } else {
        base_name.to_string()
    };

    for raw_line in content.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if is_multi && let Some(section) = line.strip_prefix('@') {
            let name = section.trim();
            if !name.is_empty() {
                current_effect = format!("{name}@{base_name}");
                continue;
            }
        }
        if current_effect.is_empty() {
            continue;
        }
        if let Some((item, min, max)) = parse_track_directive(line) {
            out.insert((current_effect.clone(), item.clone()), (min, max));
            // 単独登録名での照合も許可する
            if let Some((short, _)) = current_effect.split_once('@') {
                out.entry((short.to_string(), item)).or_insert((min, max));
            }
        }
    }
}

fn parse_track_directive(line: &str) -> Option<(String, f64, f64)> {
    let rest = line.strip_prefix("--")?;
    let body = if let Some(after) = rest.strip_prefix("track") {
        let after = after.trim_start();
        if let Some(after_at) = after.strip_prefix('@') {
            // --track@var:name,min,max,default
            let (_, spec) = after_at.split_once(':')?;
            spec
        } else {
            // --track0:name,min,max,default
            let (idx_part, spec) = after.split_once(':')?;
            if idx_part.is_empty() || !idx_part.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            spec
        }
    } else {
        return None;
    };

    let mut parts = body.split(',');
    let raw_name = parts.next()?.trim();
    let display_name = raw_name.rsplit("::").next().unwrap_or(raw_name).trim();
    if display_name.is_empty() {
        return None;
    }
    let min: f64 = parts.next()?.trim().parse().ok()?;
    let max: f64 = parts.next()?.trim().parse().ok()?;
    if !min.is_finite() || !max.is_finite() || max <= min {
        return None;
    }
    Some((display_name.to_string(), min, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_new_and_legacy_track_directives() {
        let mut map = HashMap::new();
        let src = r#"
@エフェクトA
--track@vx:X位置::X速度,-100,100,0,0.1
--track0:強さ,0,50,10,1
@エフェクトB
--track @amt:量,-10,10,0
"#;
        parse_script_source("@テスト_Su", src, &mut map);
        assert_eq!(
            map.get(&("エフェクトA@テスト_Su".to_string(), "X速度".to_string())),
            Some(&(-100.0, 100.0))
        );
        assert_eq!(
            map.get(&("エフェクトA@テスト_Su".to_string(), "強さ".to_string())),
            Some(&(0.0, 50.0))
        );
        assert_eq!(
            map.get(&("エフェクトB@テスト_Su".to_string(), "量".to_string())),
            Some(&(-10.0, 10.0))
        );
    }

    #[test]
    fn resolves_builtin_ranges() {
        let (min, max, norm) = resolve_range("標準描画", "X", 0.0);
        assert_eq!((min, max), (-2000.0, 2000.0));
        assert!((norm - 0.5).abs() < 1e-5);
        let (_, _, norm_alpha) = resolve_range("基本出力", "透明度", 0.0);
        assert!((norm_alpha - 0.0).abs() < 1e-5);
        let (lmin, lmax, lnorm_mid) = resolve_range("図形", "ライン幅", 2000.0);
        assert_eq!((lmin, lmax), (0.0, 4000.0));
        assert!((lnorm_mid - 0.5).abs() < 1e-5);
        let (_, _, lnorm_max) = resolve_range("図形", "ライン幅", 4000.0);
        assert!((lnorm_max - 1.0).abs() < 1e-5);
    }
}
