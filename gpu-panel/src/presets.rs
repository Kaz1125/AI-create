//! Named setting presets: a list of (setting id, value) pairs saved as JSON in
//! %APPDATA%\GPU Panel\presets. Loading a preset only stages the values; the user
//! reviews them on the settings page and presses 適用.

use crate::catalog::{ANISO_MODE_LEVEL_ID, ANISO_MODE_SELECTOR_ID};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub description: String,
    pub values: Vec<(u32, u32)>,
    /// Built-in examples are suggestions, not files on disk.
    pub builtin: bool,
    pub path: Option<PathBuf>,
}

pub fn dir() -> PathBuf {
    crate::sys::data_dir().join("presets")
}

impl Preset {
    pub fn to_json(&self) -> Value {
        json!({
            "format": "gpu-panel-preset",
            "version": 1,
            "name": self.name,
            "description": self.description,
            "values": self.values.iter().map(|(id, v)| json!({
                "id": format!("0x{id:08X}"),
                "name": crate::settings_db::SETTINGS.iter().find(|d| d.id == *id).map(|d| d.name).unwrap_or(""),
                "value": format!("0x{v:08X}"),
            })).collect::<Vec<_>>(),
        })
    }

    pub fn from_json(v: &Value) -> Result<Self, String> {
        if v["format"] != "gpu-panel-preset" {
            return Err("GPU Panel のプリセットファイルではありません".into());
        }
        let hex = |x: &Value| -> Option<u32> {
            let s = x.as_str()?;
            u32::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
        };
        let values = v["values"]
            .as_array()
            .ok_or("values がありません")?
            .iter()
            .map(|e| Some((hex(&e["id"])?, hex(&e["value"]).or_else(|| e["value"].as_u64().map(|n| n as u32))?)))
            .collect::<Option<Vec<_>>>()
            .ok_or("値の形式が正しくありません")?;
        Ok(Self {
            name: v["name"].as_str().unwrap_or("無題").to_string(),
            description: v["description"].as_str().unwrap_or("").to_string(),
            values,
            builtin: false,
            path: None,
        })
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("JSON を読めません: {e}"))?;
        let mut p = Self::from_json(&v)?;
        p.path = Some(path.to_path_buf());
        Ok(p)
    }

    /// Saves under the presets folder; the file name comes from the preset name.
    pub fn save(&mut self) -> Result<PathBuf, String> {
        let d = dir();
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let path = d.join(format!("{}.json", file_stem(&self.name)));
        let text = serde_json::to_string_pretty(&self.to_json()).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
        self.path = Some(path.clone());
        Ok(path)
    }
}

pub fn file_stem(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .collect();
    if s.is_empty() { "preset".into() } else { s }
}

pub fn list_user() -> Vec<Result<Preset, (PathBuf, String)>> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir())
        .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    paths.sort();
    paths.into_iter().map(|p| Preset::load(&p).map_err(|e| (p, e))).collect()
}

fn builtin(name: &str, description: &str, values: &[(u32, u32)]) -> Preset {
    Preset { name: name.into(), description: description.into(), values: values.to_vec(), builtin: true, path: None }
}

/// Example presets. They are general suggestions from public guides, not measured on this PC.
pub fn builtins() -> Vec<Preset> {
    vec![
        builtin(
            "G-SYNC 定番(Blur Busters の推奨に準拠)",
            "G-SYNC をフルスクリーンで有効、ドライバ側の垂直同期をオン、事前レンダリング 1。\
             出典: Blur Busters「G-SYNC 101: Optimal G-SYNC Settings」。同記事はさらに「ゲーム内の垂直同期はオフ」\
             「リフレッシュレートより 3 FPS 以上低い FPS 上限」を推奨しています(FPS 上限はモニター次第のため、このプリセットには含めていません)。",
            &[(0x1194F158, 1), (0x00A879CF, 0x47814940), (0x007BA09E, 1)],
        ),
        builtin(
            "低遅延(競技ゲーム向け)",
            "事前レンダリング 1、電源管理「最大パフォーマンスを優先」、シェーダーキャッシュ オン。\
             遅延を減らす一般的な設定の組み合わせです(このPCでの効果は未測定。消費電力は増えます)。",
            &[(0x007BA09E, 1), (0x1057EB71, 1), (0x00198FFF, 1)],
        ),
        builtin(
            "画質重視(テクスチャ)",
            "異方性フィルタリング 16x、テクスチャ品質「高品質」、負の LOD バイアス「クランプ」、トリリニア最適化を使わない。\
             わずかに負荷が増えます。",
            &[
                (ANISO_MODE_SELECTOR_ID, 1),
                (ANISO_MODE_LEVEL_ID, 16),
                (0x00CE2691, 0xFFFF_FFF6),
                (0x0019BB68, 1),
                (0x002ECAF2, 1),
                (0x00E73211, 0),
            ],
        ),
        builtin(
            "静音・省電力",
            "電源管理「最適電力」、操作していないアプリを 30 FPS に制限、最大フレームレート 60 FPS。\
             ファンの音や電気代を抑えたいとき向け(数値はお好みで調整してください)。",
            &[(0x1057EB71, 5), (0x10835016, 30), (0x10835002, 60)],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip() {
        for p in builtins() {
            let mut q = Preset::from_json(&p.to_json()).unwrap();
            q.builtin = true;
            assert_eq!(p, q);
        }
    }

    #[test]
    fn stems() {
        assert_eq!(file_stem("a/b:c"), "a_b_c");
        assert_eq!(file_stem("  "), "preset");
    }

    #[test]
    fn builtin_ids_known() {
        for p in builtins() {
            for (id, _) in &p.values {
                assert!(crate::settings_db::SETTINGS.iter().any(|d| d.id == *id), "0x{id:08X} in {}", p.name);
            }
        }
    }
}
