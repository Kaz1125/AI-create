# GPU Panel

NVIDIA コントロールパネル(2026年5月のドライバ 610.47 で GeForce 向け提供終了)の代わりに、
ドライバ内の 3D 設定を読み書きする Windows アプリです。Rust + egui 製。

## v1.0 の機能

- **3D 設定の管理**: グローバル設定 / プログラム設定(exe を追加して個別設定)。
  旧コントロールパネルの主な項目を日本語で表示。「すべての設定を表示」で NVAPI の全設定(英語名)も編集可能。
- **DLSS オーバーライド**: 超解像度 / レイ再構成のプリセット、SR モード、DLAA 強制、フレーム生成の上書き。
- **設定のバックアップと復元**: 全プロファイルをファイルに保存。初めて設定を適用するときは自動でバックアップ
  (`%APPDATA%\GPU Panel\backups`)。
- **GPU とドライバの情報**。

## 仕組み

- ドライバ同梱の `nvapi64.dll` を実行時に読み込み、`nvapi_QueryInterface` で DRS(Driver Settings)API を呼びます。
- 関数 ID・構造体・設定 ID は NVIDIA の [NVIDIA/nvapi](https://github.com/NVIDIA/nvapi)(MIT)に基づきます。
  `src/settings_db.rs` は `tools/gen_settings_db.py` で `NvApiDriverSettings.h` から生成しています。
- 設定の保存に管理者権限が必要な環境では、画面右下の「管理者として再起動」を使ってください。

## ビルド

- Windows: `cargo build --release`
- Linux からクロスビルド: `pip install ziglang cargo-zigbuild` → `cargo zigbuild --release --target x86_64-pc-windows-gnu`
- Linux でのプレビュー: `cargo run`(GPU 無しのデモ用ダミードライバで起動。`GPU_PANEL_PREVIEW=program|dlss|info|backup|all` で初期画面を指定)

GitHub Actions(`.github/workflows/gpu-panel.yml`)が `gpu-panel-windows-x64-v<版>` という名前で exe を出力します。

## 既知の制限

- 旧パネルの「低遅延モード: ウルトラ」とデジタルバイブランスは公開 API に無いため未対応。
- 一部項目(シェーダーキャッシュサイズの単位、マルチフレーム生成の値と倍率の対応)は実機で要確認。
