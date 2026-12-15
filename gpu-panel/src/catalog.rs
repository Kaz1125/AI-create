//! Japanese labels for the settings that the old NVIDIA Control Panel showed under
//! "3D 設定の管理", plus the DLSS override settings the NVIDIA App exposes.
//! IDs and raw values come from NVIDIA's NvApiDriverSettings.h (MIT).

#[derive(Clone, Copy)]
pub enum Kind {
    /// Pick one of fixed values.
    Choice(&'static [(u32, &'static str)]),
    /// Number with a label for 0 (e.g. "オフ").
    Number { min: u32, max: u32, zero: Option<&'static str>, unit: &'static str },
    /// Anisotropic filtering: writes ANISO_MODE_SELECTOR + ANISO_MODE_LEVEL together.
    Aniso,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Manage3D,
    Dlss,
}

pub struct Entry {
    pub page: Page,
    pub id: u32,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
}

pub const ANISO_MODE_SELECTOR_ID: u32 = 0x10D2BB16;
pub const ANISO_MODE_LEVEL_ID: u32 = 0x101E61A9;

const ON_OFF: &[(u32, &str)] = &[(0, "オフ"), (1, "オン")];
const PRESETS: &[(u32, &str)] = &[
    (0, "既定(ゲームに任せる)"),
    (0x00FF_FFFF, "最新のプリセット"),
    (1, "プリセット A"), (2, "プリセット B"), (3, "プリセット C"), (4, "プリセット D"),
    (5, "プリセット E"), (6, "プリセット F"), (7, "プリセット G"), (8, "プリセット H"),
    (9, "プリセット I"), (10, "プリセット J"), (11, "プリセット K"), (12, "プリセット L"),
    (13, "プリセット M"), (14, "プリセット N"), (15, "プリセット O"),
];

use Kind::*;
use Page::*;

pub static ENTRIES: &[Entry] = &[
    // ---- 3D 設定の管理 (旧コントロールパネルの並びに近い順) ----
    Entry { page: Manage3D, id: 0x00667329, label: "アンビエントオクルージョン",
        help: "物陰の暗がりを描き足して立体感を出します。対応ゲームのみ。",
        kind: Choice(&[(0, "オフ"), (1, "低"), (2, "中"), (3, "高")]) },
    Entry { page: Manage3D, id: ANISO_MODE_LEVEL_ID, label: "異方性フィルタリング",
        help: "斜めから見たテクスチャをくっきりさせます。",
        kind: Aniso },
    Entry { page: Manage3D, id: 0x1074C972, label: "アンチエイリアシング - FXAA",
        help: "軽量な後処理型のアンチエイリアシングを強制します。",
        kind: Choice(ON_OFF) },
    Entry { page: Manage3D, id: 0x0098C1AC, label: "マルチフレームサンプリング AA (MFAA)",
        help: "MSAA を使うゲームで、少ない負荷で同等の品質を狙います。",
        kind: Choice(ON_OFF) },
    Entry { page: Manage3D, id: 0x007BA09E, label: "最大事前レンダリングフレーム数(低遅延)",
        help: "CPU が先に準備するフレーム数。1 にすると入力遅延が減ります。旧パネルの「低遅延モード: オン」に相当。「ウルトラ」は公開 API に無いため未対応です。",
        kind: Choice(&[(0, "アプリケーション制御"), (1, "1"), (2, "2"), (3, "3"), (4, "4")]) },
    Entry { page: Manage3D, id: 0x10835002, label: "最大フレームレート",
        help: "ドライバ側でフレームレートの上限をかけます。",
        kind: Number { min: 0, max: 1023, zero: Some("オフ"), unit: "FPS" } },
    Entry { page: Manage3D, id: 0x10835016, label: "アイドル時の最大フレームレート",
        help: "操作が無いアプリのフレームレートを抑えます(NVAPI 名: Idle Application Max FPS Limit)。",
        kind: Number { min: 0, max: 1023, zero: Some("オフ"), unit: "FPS" } },
    Entry { page: Manage3D, id: 0x1194F158, label: "G-SYNC(可変リフレッシュレート)",
        help: "G-SYNC / G-SYNC Compatible を有効にする範囲。対応モニターが必要です。",
        kind: Choice(&[(0, "無効"), (1, "フルスクリーンのみ"), (2, "フルスクリーンとウィンドウ")]) },
    Entry { page: Manage3D, id: 0x10A879CE, label: "可変リフレッシュレート(このプログラム)",
        help: "G-SYNC をアプリ単位で許可するかどうか。",
        kind: Choice(&[(1, "有効"), (0, "無効")]) },
    Entry { page: Manage3D, id: 0x20D690F8, label: "Vulkan / OpenGL の表示方法",
        help: "Vulkan/OpenGL の画面表示を DXGI 経由にするか。",
        kind: Choice(&[(2, "自動"), (0, "ネイティブを優先"), (1, "DXGI レイヤーを優先")]) },
    Entry { page: Manage3D, id: 0x1057EB71, label: "電源管理モード",
        help: "GPU のクロックの上げ方。「最大パフォーマンスを優先」は常に高クロックになり消費電力が増えます。",
        kind: Choice(&[(5, "最適電力(既定)"), (0, "アダプティブ"), (1, "最大パフォーマンスを優先"),
                       (3, "一貫したパフォーマンスを優先"), (2, "ドライバ制御"), (4, "最小電力を優先")]) },
    Entry { page: Manage3D, id: 0x0064B541, label: "優先リフレッシュレート",
        help: "フルスクリーン時に使うリフレッシュレート。",
        kind: Choice(&[(0, "アプリケーション制御"), (1, "利用可能な最高値")]) },
    Entry { page: Manage3D, id: 0x00198FFF, label: "シェーダーキャッシュ",
        help: "コンパイル済みシェーダーをディスクに保存し、カクつきを減らします。",
        kind: Choice(ON_OFF) },
    Entry { page: Manage3D, id: 0x00AC8497, label: "シェーダーキャッシュの最大サイズ",
        help: "既定値は 16384(0x4000)。単位はヘッダに記載が無いため生の値で表示しています。",
        kind: Number { min: 0, max: u32::MAX, zero: None, unit: "" } },
    Entry { page: Manage3D, id: 0x00E73211, label: "テクスチャフィルタリング - 異方性サンプル最適化",
        help: "異方性フィルタリングのサンプル数を減らして軽くします。",
        kind: Choice(ON_OFF) },
    Entry { page: Manage3D, id: 0x0019BB68, label: "テクスチャフィルタリング - 負の LOD バイアス",
        help: "「クランプ」にするとテクスチャのちらつきが減ることがあります。",
        kind: Choice(&[(0, "許可"), (1, "クランプ")]) },
    Entry { page: Manage3D, id: 0x00CE2691, label: "テクスチャフィルタリング - 品質",
        help: "テクスチャ品質と速度のバランス。",
        kind: Choice(&[(0xFFFF_FFF6, "高品質"), (0, "品質"), (0x0A, "パフォーマンス"), (0x14, "高パフォーマンス")]) },
    Entry { page: Manage3D, id: 0x002ECAF2, label: "テクスチャフィルタリング - トリリニア最適化",
        help: "設定名 PS_TEXFILTER_DISABLE_TRILIN_SLOPE。オンにすると最適化を無効化(=画質優先)します。",
        kind: Choice(&[(0, "最適化を使う"), (1, "最適化を使わない")]) },
    Entry { page: Manage3D, id: 0x20C1221E, label: "スレッドした最適化",
        help: "OpenGL の処理を複数スレッドに分けます。",
        kind: Choice(&[(0, "自動"), (1, "オン"), (2, "オフ")]) },
    Entry { page: Manage3D, id: 0x20FDD1F9, label: "トリプルバッファリング(OpenGL)",
        help: "垂直同期オン時のフレームレート低下を和らげます。",
        kind: Choice(ON_OFF) },
    Entry { page: Manage3D, id: 0x00A879CF, label: "垂直同期",
        help: "画面のティアリングを防ぎます。「高速」は Fast Sync。",
        kind: Choice(&[(0x60925292, "3D アプリケーション設定を使用する"), (0x08416747, "オフ"),
                       (0x47814940, "オン"), (0x18888888, "高速"),
                       (0x32610244, "1/2 リフレッシュレート"), (0x71271021, "1/3 リフレッシュレート"),
                       (0x13245256, "1/4 リフレッシュレート")]) },
    Entry { page: Manage3D, id: 0x005A375C, label: "垂直同期 - アダプティブ",
        help: "フレームレートがリフレッシュレートを下回ったときだけ垂直同期を外します。",
        kind: Choice(&[(0x96861077, "無効"), (0x99941284, "アダプティブ")]) },
    Entry { page: Manage3D, id: 0x10111133, label: "仮想現実 - 事前レンダリングフレーム数",
        help: "VR 用の事前レンダリングフレーム数。",
        kind: Choice(&[(0, "アプリケーション制御"), (1, "1"), (2, "2"), (3, "3"), (4, "4")]) },

    // ---- DLSS オーバーライド ----
    Entry { page: Dlss, id: 0x10E41E01, label: "超解像度(SR) のオーバーライド",
        help: "オンにすると下のプリセット/モード指定がゲームより優先されます。",
        kind: Choice(ON_OFF) },
    Entry { page: Dlss, id: 0x10E41DF3, label: "超解像度(SR) のプリセット",
        help: "使う DLSS モデル。「最新」は常に最新のプリセットを使います。",
        kind: Choice(PRESETS) },
    Entry { page: Dlss, id: 0x10AFB768, label: "超解像度(SR) のモード",
        help: "内部解像度の倍率。",
        kind: Choice(&[(3, "ゲームの設定に従う"), (4, "DLAA"), (2, "クオリティ"), (1, "バランス"),
                       (0, "パフォーマンス"), (5, "ウルトラパフォーマンス")]) },
    Entry { page: Dlss, id: 0x10E41DF4, label: "DLAA を強制",
        help: "DLSS を使うゲームでネイティブ解像度の DLAA にします。",
        kind: Choice(&[(0, "既定"), (1, "DLAA を強制")]) },
    Entry { page: Dlss, id: 0x10E41E02, label: "レイ再構成(RR) のオーバーライド",
        help: "オンにすると下のプリセット指定がゲームより優先されます。",
        kind: Choice(ON_OFF) },
    Entry { page: Dlss, id: 0x10E41DF7, label: "レイ再構成(RR) のプリセット",
        help: "",
        kind: Choice(PRESETS) },
    Entry { page: Dlss, id: 0x10E41E03, label: "フレーム生成(FG) のオーバーライド",
        help: "オンにすると下の生成フレーム数がゲームより優先されます。",
        kind: Choice(ON_OFF) },
    Entry { page: Dlss, id: 0x104D6667, label: "マルチフレーム生成のフレーム数",
        help: "NVAPI 名: Override DLSSG multi-frame count(0=オフ、1〜15)。RTX 50 シリーズ向け。値と倍率の対応は実機で要確認。",
        kind: Number { min: 0, max: 15, zero: Some("オフ"), unit: "" } },
];

/// Groups shown as cards on the settings pages, in display order.
pub const CATEGORIES: &[(Page, &str, &[u32])] = &[
    (Manage3D, "遅延とフレームレート", &[0x007BA09E, 0x10835002, 0x10835016, 0x1057EB71]),
    (Manage3D, "同期とリフレッシュレート", &[0x1194F158, 0x10A879CE, 0x00A879CF, 0x005A375C, 0x0064B541, 0x20FDD1F9]),
    (Manage3D, "画質(アンチエイリアス・陰影)", &[0x00667329, 0x1074C972, 0x0098C1AC]),
    (Manage3D, "テクスチャ", &[ANISO_MODE_LEVEL_ID, 0x00CE2691, 0x00E73211, 0x0019BB68, 0x002ECAF2]),
    (Manage3D, "シェーダーキャッシュ・API・VR", &[0x00198FFF, 0x00AC8497, 0x20C1221E, 0x20D690F8, 0x10111133]),
    (Dlss, "超解像度 (SR) と DLAA", &[0x10E41E01, 0x10E41DF3, 0x10AFB768, 0x10E41DF4]),
    (Dlss, "レイ再構成 (RR)", &[0x10E41E02, 0x10E41DF7]),
    (Dlss, "フレーム生成 (FG)", &[0x10E41E03, 0x104D6667]),
];

pub fn entry(id: u32) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_one_category() {
        for e in ENTRIES {
            let n = CATEGORIES.iter().filter(|c| c.0 == e.page && c.2.contains(&e.id)).count();
            assert_eq!(n, 1, "{}", e.label);
        }
        for c in CATEGORIES {
            for id in c.2 {
                assert!(entry(*id).is_some(), "0x{id:08X}");
            }
        }
    }
}
