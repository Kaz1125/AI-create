use crate::catalog::{self, Entry, Kind, Page};
use crate::driver_ui::{DriverPage, Request};
use crate::drs::{self, GpuInfo, ProfileInfo, Session, SettingValue, Source};
use crate::nvapi::Handle;
use crate::settings_db::SETTINGS;
use crate::presets::{self, Preset};
use crate::sys;
use crate::theme;
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nav {
    Info,
    Manage3D,
    Dlss,
    Presets,
    Backup,
    Driver,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Global,
    Program,
}

#[derive(Clone, Copy, Debug)]
enum Pending {
    Set(u32),
    Default,
}

pub struct App {
    nav: Nav,
    tab: Tab,
    session: Option<Session>,
    load_error: Option<String>,
    info: Result<GpuInfo, String>,
    admin: bool,

    global: Option<Handle>,
    global_name: String,
    programs: Option<Vec<ProfileInfo>>,
    program_filter: String,
    only_user_programs: bool,
    selected_program: Option<usize>,

    values: HashMap<u32, SettingValue>,
    values_for: Option<Handle>,
    pending: HashMap<u32, Pending>,
    show_all: bool,
    all_filter: String,
    hex_edit: HashMap<u32, String>,

    backed_up: bool,
    backups: Vec<PathBuf>,
    status: Option<(String, bool)>,

    drv: DriverPage,
    pending_restore: Option<(PathBuf, String)>,

    search: String,
    category: Option<usize>,
    only_changed: bool,
    save_preset: Option<(String, String)>,
    queued_preset: Option<Preset>,
    user_presets: Option<Vec<Result<Preset, (PathBuf, String)>>>,
    confirm_delete_preset: Option<PathBuf>,
}

impl App {
    pub fn new() -> Self {
        let (session, load_error) = match Session::open() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e)),
        };
        let (global, global_name) = match session.as_ref().map(|s| s.global_profile()) {
            Some(Ok(h)) => {
                let name = session.as_ref().unwrap().profile_name(h).unwrap_or_default();
                (Some(h), name)
            }
            _ => (None, String::new()),
        };
        let mut app = Self {
            nav: Nav::Manage3D,
            tab: Tab::Global,
            session,
            load_error,
            info: drs::gpu_info(),
            admin: sys::is_admin(),
            global,
            global_name,
            programs: None,
            program_filter: String::new(),
            only_user_programs: false,
            selected_program: None,
            values: HashMap::new(),
            values_for: None,
            pending: HashMap::new(),
            show_all: false,
            all_filter: String::new(),
            hex_edit: HashMap::new(),
            backed_up: false,
            backups: Vec::new(),
            status: None,
            drv: DriverPage::new(),
            pending_restore: None,
            search: String::new(),
            category: None,
            only_changed: false,
            save_preset: None,
            queued_preset: None,
            user_presets: None,
            confirm_delete_preset: None,
        };
        app.check_pending_restore();
        app.refresh_backups();
        #[cfg(not(windows))]
        app.preview_from_env();
        app
    }

    /// Preview builds only: `GPU_PANEL_PREVIEW=info|3d|dlss|backup|program|all|pending`.
    #[cfg(not(windows))]
    fn preview_from_env(&mut self) {
        let v = std::env::var("GPU_PANEL_PREVIEW").unwrap_or_default();
        match v.as_str() {
            "info" => self.nav = Nav::Info,
            "presets" => self.nav = Nav::Presets,
            "savepreset" => {
                if let Some(g) = self.global {
                    self.load_values(g);
                }
                self.pending.insert(0x007BA09E, Pending::Set(1));
                self.save_preset = Some(("マイ設定".into(), String::new()));
            }
            "loadpreset" => {
                let p = presets::builtins().remove(0);
                self.load_preset(p, Tab::Global);
            }
            "dlss" => self.nav = Nav::Dlss,
            "backup" => self.nav = Nav::Backup,
            "driver" => self.nav = Nav::Driver,
            "driver2" => {
                self.nav = Nav::Driver;
                self.drv.preselect = Some(2);
                self.admin = true;
            }
            "all" => self.show_all = true,
            "program" => {
                self.tab = Tab::Program;
                self.ensure_programs();
                self.selected_program = Some(1);
            }
            "pending" => {
                if let Some(g) = self.global {
                    self.load_values(g);
                }
                self.pending.insert(0x00A879CF, Pending::Set(0x47814940));
            }
            _ => {}
        }
    }

    fn current_driver(&self) -> String {
        self.info.as_ref().map(|i| i.driver_version.clone()).unwrap_or_default()
    }

    fn gpu_name(&self) -> String {
        self.info.as_ref().ok().and_then(|i| i.gpus.first().map(|g| g.0.clone())).unwrap_or_default()
    }

    /// After a clean install, offer to restore the 3D settings saved before it.
    fn check_pending_restore(&mut self) {
        let marker = sys::data_dir().join("pending-restore.txt");
        let Ok(text) = std::fs::read_to_string(&marker) else { return };
        let mut lines = text.lines();
        let (Some(path), Some(old)) = (lines.next(), lines.next()) else { return };
        if old.trim() != self.current_driver() && PathBuf::from(path).exists() {
            self.pending_restore = Some((PathBuf::from(path), old.trim().to_string()));
        }
    }

    fn handle_driver_request(&mut self, req: Request) {
        match req {
            Request::None => {}
            Request::RelaunchAdmin => {
                if sys::relaunch_as_admin() {
                    std::process::exit(0);
                }
            }
            Request::BackupThenInstall { entry, opts } => {
                let backup = if opts.download_only || self.session.is_none() {
                    None
                } else {
                    match self.make_backup(&format!("before-driver-{}", entry.version)) {
                        Ok(p) => Some(p),
                        Err(e) => {
                            self.err(format!("3D 設定のバックアップに失敗したため中止しました: {e}"));
                            return;
                        }
                    }
                };
                let cur = self.current_driver();
                self.drv.start_job(entry, opts, backup, cur);
            }
        }
    }

    fn pending_restore_ui(&mut self, ui: &mut egui::Ui) {
        let Some((path, old)) = self.pending_restore.clone() else { return };
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    Color32::from_rgb(240, 190, 60),
                    format!("ドライバ {old} からの更新を検出しました。更新前の 3D 設定を復元しますか?"),
                );
                if ui.button("復元する").clicked() {
                    self.restore_from(path.clone());
                    let _ = std::fs::remove_file(sys::data_dir().join("pending-restore.txt"));
                    self.pending_restore = None;
                }
                if ui.button("復元しない").clicked() {
                    let _ = std::fs::remove_file(sys::data_dir().join("pending-restore.txt"));
                    self.pending_restore = None;
                }
            });
        });
        ui.add_space(6.0);
    }

    fn ok(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), false));
    }
    fn err(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), true));
    }

    fn current_profile(&self) -> Option<Handle> {
        match self.tab {
            Tab::Global => self.global,
            Tab::Program => self
                .selected_program
                .and_then(|i| self.programs.as_ref().and_then(|p| p.get(i)).map(|p| p.handle)),
        }
    }

    fn load_values(&mut self, p: Handle) {
        let Some(s) = &self.session else { return };
        let mut map = HashMap::new();
        let mut first_err = None;
        for def in SETTINGS {
            match s.get(p, def.id) {
                Ok(Some(v)) => {
                    map.insert(def.id, v);
                }
                Ok(None) => {}
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        // Settings stored on the profile but unknown to the header (rare) are added too.
        if let Ok(extra) = s.settings_of(p) {
            for (id, v) in extra {
                map.entry(id).or_insert(v);
            }
        }
        self.values = map;
        self.values_for = Some(p);
        self.pending.clear();
        self.hex_edit.clear();
        if let Some(e) = first_err {
            self.err(format!("一部の設定を読み込めませんでした: {e}"));
        }
    }

    fn ensure_programs(&mut self) {
        if self.programs.is_some() {
            return;
        }
        let Some(s) = &self.session else { return };
        match s.profiles_with_apps() {
            Ok(mut list) => {
                list.sort_by_key(|p| p.name.to_lowercase());
                self.programs = Some(list);
            }
            Err(e) => {
                self.programs = Some(Vec::new());
                self.err(format!("プログラム一覧を取得できません: {e}"));
            }
        }
    }

    fn refresh_backups(&mut self) {
        let mut v: Vec<PathBuf> = std::fs::read_dir(sys::backup_dir())
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        v.sort();
        v.reverse();
        self.backups = v;
    }

    fn make_backup(&mut self, prefix: &str) -> Result<PathBuf, String> {
        let s = self.session.as_ref().ok_or("NVAPI が使えません")?;
        let dir = sys::backup_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = format!("{prefix}-{}.nip", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        let path = dir.join(name);
        s.export(&path)?;
        self.refresh_backups();
        Ok(path)
    }

    fn apply(&mut self) {
        let Some(p) = self.current_profile() else { return };
        if self.pending.is_empty() {
            return;
        }
        if !self.backed_up {
            match self.make_backup("auto") {
                Ok(_) => self.backed_up = true,
                Err(e) => {
                    self.err(format!("変更前のバックアップに失敗したため適用を中止しました: {e}"));
                    return;
                }
            }
        }
        let s = self.session.as_ref().unwrap();
        let mut errors = Vec::new();
        for (id, pend) in &self.pending {
            let r = match pend {
                Pending::Set(v) => s.set_dword(p, *id, *v),
                Pending::Default => s.restore_default(p, *id),
            };
            if let Err(e) = r {
                errors.push(format!("{}: {e}", setting_title(*id)));
            }
        }
        let save = s.save();
        let n = self.pending.len();
        self.load_values(p);
        match (errors.is_empty(), save) {
            (true, Ok(())) => self.ok(format!("{n} 件の設定を適用しました。ゲームを再起動すると反映されます。")),
            (_, Err(e)) => self.err(format!("保存に失敗しました: {e}")),
            (false, Ok(())) => self.err(format!("一部失敗しました: {}", errors.join(" / "))),
        }
    }

    // ------------------------------------------------------------------ UI

    fn nav_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("■").color(theme::ACCENT).size(20.0));
            ui.label(RichText::new(crate::APP_NAME).size(20.0).strong().color(Color32::WHITE));
        });
        ui.label(RichText::new(format!("{}  NVIDIA 設定ツール", crate::APP_VERSION)).small().color(theme::MUTED));
        ui.add_space(14.0);
        let items: [(Option<&str>, Nav, &str); 6] = [
            (None, Nav::Info, "ホーム"),
            (Some("グラフィック設定"), Nav::Manage3D, "3D 設定"),
            (None, Nav::Dlss, "DLSS オーバーライド"),
            (None, Nav::Presets, "プリセット"),
            (Some("システム"), Nav::Driver, "ドライバの管理"),
            (None, Nav::Backup, "バックアップと復元"),
        ];
        for (section, nav, label) in items {
            if let Some(sec) = section {
                ui.add_space(10.0);
                ui.label(RichText::new(sec).small().color(theme::MUTED));
            }
            let on = self.nav == nav;
            let text = RichText::new(format!("  {label}")).size(15.0).color(if on { Color32::WHITE } else { Color32::from_rgb(200, 205, 210) });
            let btn = egui::Button::new(text)
                .fill(if on { theme::ACCENT_DIM } else { Color32::TRANSPARENT })
                .stroke(egui::Stroke::NONE)
                .min_size(egui::vec2(ui.available_width(), 34.0));
            if ui.add(btn).clicked() {
                self.nav = nav;
            }
        }
        if let Some(n) = Some(self.pending.len()).filter(|n| *n > 0) {
            ui.add_space(14.0);
            theme::badge(ui, &format!("未適用の変更 {n} 件"), theme::WARN);
        }
    }

    fn info_ui(&mut self, ui: &mut egui::Ui) {
        theme::page_header(ui, "ホーム", "この PC の GPU とドライバの状態です。");
        let info = self.info.clone();
        match &info {
            Ok(info) => {
                ui.columns(2, |cols| {
                    theme::card(&mut cols[0], "GPU", |ui| {
                        for (name, kb) in &info.gpus {
                            ui.label(RichText::new(name).size(19.0).strong().color(Color32::WHITE));
                            ui.label(RichText::new(format!("ビデオメモリ {:.1} GB", *kb as f64 / 1024.0 / 1024.0)).color(theme::MUTED));
                        }
                    });
                    theme::card(&mut cols[1], "ドライバ", |ui| {
                        ui.label(RichText::new(&info.driver_version).size(19.0).strong().color(Color32::WHITE));
                        ui.label(RichText::new(format!("ブランチ {}", info.branch)).color(theme::MUTED));
                        ui.horizontal(|ui| {
                            if ui.button("更新・おすすめの版を確認").clicked() {
                                self.nav = Nav::Driver;
                            }
                        });
                    });
                });
            }
            Err(e) => {
                theme::card(ui, "", |ui| {
                    ui.colored_label(theme::ERR, e);
                });
            }
        }
        theme::card(ui, "すぐに使う", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (nav, label) in [
                    (Nav::Manage3D, "3D 設定を変える"),
                    (Nav::Dlss, "DLSS を上書きする"),
                    (Nav::Presets, "プリセットを使う"),
                    (Nav::Backup, "設定をバックアップ"),
                ] {
                    if ui.add(egui::Button::new(label).min_size(egui::vec2(170.0, 40.0))).clicked() {
                        self.nav = nav;
                    }
                }
            });
        });
        theme::card(ui, "状態", |ui| {
            egui::Grid::new("info").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                ui.label(RichText::new("グローバルプロファイル").color(theme::MUTED));
                ui.label(&self.global_name);
                ui.end_row();
                ui.label(RichText::new("管理者権限").color(theme::MUTED));
                ui.label(if self.admin { "あり" } else { "なし(ドライバのインストールには必要)" });
                ui.end_row();
                ui.label(RichText::new("バックアップ").color(theme::MUTED));
                ui.label(format!("{} 件", self.backups.len()));
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "このアプリは NVIDIA の公開 API(NVAPI)でドライバ内の 3D 設定を読み書きします。\
                     旧 NVIDIA コントロールパネルと同じ設定ストアを使うため、ここで変えた値はゲームにそのまま効きます。",
                )
                .small()
                .color(theme::MUTED),
            );
        });
    }

    fn backup_ui(&mut self, ui: &mut egui::Ui) {
        theme::page_header(
            ui,
            "バックアップと復元",
            "3D 設定(全プロファイル)をファイルに保存し、あとで戻せます。設定を初めて適用するときは自動でもバックアップします。",
        );
        theme::card(ui, "", |ui| {
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("今すぐバックアップ")).clicked() {
                    match self.make_backup("manual") {
                        Ok(p) => self.ok(format!("バックアップしました: {}", p.display())),
                        Err(e) => self.err(format!("バックアップに失敗しました: {e}")),
                    }
                }
                if ui.button("ファイルから復元…").clicked() {
                    if let Some(path) = sys::pick_file("NVIDIA プロファイル", &["nip", "txt", "xml"]) {
                        self.restore_from(path);
                    }
                }
                if ui.button("フォルダを開く").clicked() {
                    sys::open_folder(&sys::backup_dir());
                }
            });
        });
        let mut restore = None;
        theme::card(ui, "保存済みのバックアップ", |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                if self.backups.is_empty() {
                    ui.label(RichText::new("バックアップはまだありません。").color(theme::MUTED));
                }
                for b in &self.backups {
                    ui.horizontal(|ui| {
                        ui.label(b.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("この時点に戻す").clicked() {
                                restore = Some(b.clone());
                            }
                        });
                    });
                }
            });
        });
        if let Some(p) = restore {
            self.restore_from(p);
        }
    }

    fn presets_ui(&mut self, ui: &mut egui::Ui) {
        if self.user_presets.is_none() {
            self.user_presets = Some(presets::list_user());
        }
        let program_name = self.selected_program.and_then(|i| self.programs.as_ref().and_then(|l| l.get(i))).map(|p| p.name.clone());
        let mut action: Option<(Preset, Option<Tab>)> = None;
        let mut delete: Option<PathBuf> = None;
        egui::ScrollArea::vertical().id_salt("presets").auto_shrink([false, false]).show(ui, |ui| {
            theme::page_header(
                ui,
                "プリセット",
                "設定の組み合わせに名前を付けて保存し、グローバルやゲームごとにまとめて読み込めます。読み込んだ値は「適用」を押すまで保存されません。",
            );
            theme::card(ui, "", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("保存するには、3D 設定 / DLSS の画面で値を変えてから「プリセットとして保存…」を押します。");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("フォルダを開く").clicked() {
                            let _ = std::fs::create_dir_all(presets::dir());
                            sys::open_folder(&presets::dir());
                        }
                        if ui.button("ファイルから取り込む…").clicked() {
                            if let Some(path) = sys::pick_file("GPU Panel プリセット", &["json"]) {
                                match Preset::load(&path).and_then(|mut p| p.save().map(|_| p)) {
                                    Ok(p) => {
                                        self.ok(format!("プリセット「{}」を取り込みました", p.name));
                                        self.user_presets = None;
                                    }
                                    Err(e) => self.err(format!("取り込めません: {e}")),
                                }
                            }
                        }
                    });
                });
            });

            let user = self.user_presets.clone().unwrap_or_default();
            theme::card(ui, "保存したプリセット", |ui| {
                if user.is_empty() {
                    ui.label(RichText::new("まだありません。").color(theme::MUTED));
                }
                for item in &user {
                    match item {
                        Ok(p) => {
                            if let Some(a) = self.preset_row(ui, p, program_name.as_deref(), &mut delete) {
                                action = Some(a);
                            }
                        }
                        Err((path, e)) => {
                            ui.colored_label(theme::ERR, format!("{}: {e}", path.display()));
                        }
                    }
                }
            });
            theme::card(ui, "組み込みの例(提案)", |ui| {
                ui.label(
                    RichText::new("一般的なガイドに基づく例です。この PC で効果を測ったものではありません。読み込んだあと内容を確認してから適用してください。")
                        .small()
                        .color(theme::MUTED),
                );
                ui.add_space(4.0);
                for p in presets::builtins() {
                    if let Some(a) = self.preset_row(ui, &p, program_name.as_deref(), &mut delete) {
                        action = Some(a);
                    }
                }
            });
        });
        if let Some((p, tab)) = action {
            match tab {
                Some(t) => self.load_preset(p, t),
                None => {
                    let mut copy = p.clone();
                    copy.builtin = false;
                    match copy.save() {
                        Ok(_) => {
                            self.ok(format!("「{}」を保存したプリセットにコピーしました。JSON を編集して調整できます。", copy.name));
                            self.user_presets = None;
                        }
                        Err(e) => self.err(e),
                    }
                }
            }
        }
        if let Some(path) = delete {
            match std::fs::remove_file(&path) {
                Ok(()) => self.ok("プリセットを削除しました"),
                Err(e) => self.err(format!("削除できません: {e}")),
            }
            self.user_presets = None;
            self.confirm_delete_preset = None;
        }
    }

    /// One preset with its actions. Returns (preset, Some(tab)) to load, or (preset, None) to copy.
    fn preset_row(&mut self, ui: &mut egui::Ui, p: &Preset, program: Option<&str>, delete: &mut Option<PathBuf>) -> Option<(Preset, Option<Tab>)> {
        let mut out = None;
        egui::Frame::new().fill(Color32::from_rgb(42, 46, 51)).corner_radius(egui::CornerRadius::same(7)).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&p.name).strong().size(15.5).color(Color32::WHITE));
                theme::badge(ui, &format!("{} 項目", p.values.len()), theme::MUTED);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(path) = &p.path {
                        if self.confirm_delete_preset.as_ref() == Some(path) {
                            if ui.button(RichText::new("本当に削除").color(theme::ERR)).clicked() {
                                *delete = Some(path.clone());
                            }
                        } else if ui.small_button("削除").clicked() {
                            self.confirm_delete_preset = Some(path.clone());
                        }
                    }
                    if p.builtin && ui.small_button("コピーして編集").on_hover_text("保存したプリセットとして複製します").clicked() {
                        out = Some((p.clone(), None));
                    }
                    let prog_label = match program {
                        Some(n) => format!("「{n}」に読み込む"),
                        None => "プログラム別に読み込む".to_string(),
                    };
                    if ui.button(prog_label).on_hover_text("プログラム設定に読み込みます(プログラムを選んでいなければ選択画面に移ります)").clicked() {
                        out = Some((p.clone(), Some(Tab::Program)));
                    }
                    if ui.add(theme::primary_button("グローバルに読み込む")).clicked() {
                        out = Some((p.clone(), Some(Tab::Global)));
                    }
                });
            });
            if !p.description.is_empty() {
                ui.label(RichText::new(&p.description).size(12.5).color(theme::MUTED));
            }
            egui::CollapsingHeader::new("内容").id_salt(("pv", &p.name, p.builtin)).show(ui, |ui| {
                egui::Grid::new(("pvg", &p.name, p.builtin)).num_columns(2).spacing([18.0, 3.0]).show(ui, |ui| {
                    for (id, v) in &p.values {
                        ui.label(setting_title(*id));
                        ui.label(value_text(*id, *v));
                        ui.end_row();
                    }
                });
            });
        });
        ui.add_space(4.0);
        out
    }

    fn restore_from(&mut self, path: PathBuf) {
        let Some(s) = &self.session else { return };
        match s.import(&path) {
            Ok(()) => {
                // Profile handles are invalid after a reload; refetch everything.
                self.global = s.global_profile().ok();
                self.programs = None;
                self.selected_program = None;
                self.values_for = None;
                self.ok(format!("復元しました: {}", path.display()));
            }
            Err(e) => self.err(format!("復元に失敗しました: {e}")),
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui, page: Page) {
        // Sticky apply bar first, so the scroll area below gets the remaining height.
        let n = self.pending.len();
        egui::Panel::bottom(("applybar", page as u8)).frame(
            egui::Frame::new()
                .fill(if n > 0 { theme::CARD_PENDING } else { theme::PANEL })
                .inner_margin(egui::Margin::symmetric(14, 10)),
        )
        .show(ui, |ui| self.apply_bar(ui));

        if page == Page::Manage3D {
            theme::page_header(ui, "3D 設定", "グローバル設定はすべてのゲームに、プログラム設定は指定したゲームだけに使われます。");
        } else {
            theme::page_header(ui, "DLSS オーバーライド", "DLSS 対応ゲームで、使う DLSS のモデルやモードをドライバ側から上書きします。");
        }

        theme::card(ui, "", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("設定する対象").strong());
                let mut tab = self.tab;
                ui.selectable_value(&mut tab, Tab::Global, "  グローバル(すべてのゲーム)  ");
                ui.selectable_value(&mut tab, Tab::Program, "  プログラム別  ");
                if tab != self.tab {
                    self.tab = tab;
                    self.values_for = None;
                }
                if self.tab == Tab::Program {
                    if let Some(name) = self.selected_program.and_then(|i| self.programs.as_ref().and_then(|l| l.get(i))).map(|p| p.name.clone()) {
                        ui.separator();
                        theme::badge(ui, &name, theme::ACCENT);
                    }
                }
            });
            if self.tab == Tab::Program {
                ui.add_space(4.0);
                self.ensure_programs();
                self.program_picker(ui);
            }
        });

        if let Some(q) = &self.queued_preset {
            if self.current_profile().is_none() {
                let name = q.name.clone();
                theme::card(ui, "", |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(theme::WARN, format!("プリセット「{name}」を読み込むプログラムを上の一覧から選んでください。"));
                        if ui.button("やめる").clicked() {
                            self.queued_preset = None;
                        }
                    });
                });
            }
        }

        let Some(p) = self.current_profile() else {
            if self.tab == Tab::Program && self.queued_preset.is_none() {
                ui.label(RichText::new("上の一覧からプログラムを選ぶか、「追加…」で実行ファイルを選んでください。").color(theme::MUTED));
            }
            return;
        };
        if self.values_for != Some(p) {
            self.load_values(p);
        }
        if let Some(q) = self.queued_preset.take() {
            let mut count = 0;
            for (id, v) in &q.values {
                if self.effective(*id) != Some(*v) || self.values.get(id).is_none_or(|x| x.source != Source::ThisProfileUser) {
                    self.pending.insert(*id, Pending::Set(*v));
                    count += 1;
                }
            }
            self.ok(format!("プリセット「{}」の {count} 項目を読み込みました。内容を確認して「適用」を押すと保存されます。", q.name));
        }

        self.save_preset_ui(ui);

        // Toolbar: search, categories, filters.
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("設定を検索(例: 垂直同期、遅延、DLSS)").desired_width(280.0));
            if !self.search.is_empty() && ui.small_button("クリア").clicked() {
                self.search.clear();
            }
            ui.separator();
            if !self.show_all {
                ui.selectable_value(&mut self.category, None, "すべて");
                for (i, c) in catalog::CATEGORIES.iter().enumerate().filter(|(_, c)| c.0 == page) {
                    ui.selectable_value(&mut self.category, Some(i), c.1);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.only_changed, "変更した項目だけ表示");
            if page == Page::Manage3D {
                ui.checkbox(&mut self.show_all, "すべての設定(詳細・英語名)");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("プリセットとして保存…").on_hover_text("このプロファイルで変更している値(未適用を含む)を名前を付けて保存します").clicked() {
                    self.save_preset = Some((String::new(), String::new()));
                }
            });
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical().id_salt(("settings", page as u8)).auto_shrink([false, false]).show(ui, |ui| {
            if self.show_all && page == Page::Manage3D {
                theme::card(ui, "すべての設定", |ui| {
                    egui::ScrollArea::horizontal().id_salt("allh").show(ui, |ui| self.all_settings_grid(ui));
                });
            } else {
                self.category_cards(ui, page);
            }
        });
    }

    fn apply_bar(&mut self, ui: &mut egui::Ui) {
        let n = self.pending.len();
        ui.horizontal(|ui| {
            if n > 0 {
                ui.label(RichText::new(format!("● 未適用の変更が {n} 件あります")).color(theme::WARN).strong());
            } else {
                ui.label(RichText::new("変更はすべて保存されています").color(theme::MUTED));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(n > 0, theme::primary_button(format!("適用 ({n})"))).clicked() {
                    self.apply();
                }
                if ui.add_enabled(n > 0, egui::Button::new("変更を取り消す")).clicked() {
                    self.pending.clear();
                    self.hex_edit.clear();
                }
                let label = if self.tab == Tab::Global { "すべて既定値に戻す" } else { "このプログラムを既定値に戻す" };
                if ui.button(label).on_hover_text("このプロファイルの変更をすべて NVIDIA の既定値に戻します(適用ボタンで確定)").clicked() {
                    for id in self.values.iter().filter(|(_, v)| v.source == Source::ThisProfileUser).map(|(k, _)| *k).collect::<Vec<_>>() {
                        self.pending.insert(id, Pending::Default);
                    }
                }
            });
        });
    }

    fn save_preset_ui(&mut self, ui: &mut egui::Ui) {
        let Some((mut name, mut desc)) = self.save_preset.take() else { return };
        let values = self.preset_values();
        let mut keep = true;
        theme::card_frame(theme::CARD_HI).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("プリセットとして保存").strong().size(16.0));
            ui.label(RichText::new(format!("このプロファイルで変更している {} 項目(未適用の変更を含む)を保存します。", values.len())).color(theme::MUTED));
            egui::Grid::new("savepreset").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("名前");
                ui.add(egui::TextEdit::singleline(&mut name).hint_text("例: FPS ゲーム用").desired_width(320.0));
                ui.end_row();
                ui.label("メモ");
                ui.add(egui::TextEdit::singleline(&mut desc).hint_text("任意").desired_width(420.0));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                let can = !name.trim().is_empty() && !values.is_empty();
                if ui.add_enabled(can, theme::primary_button("保存")).clicked() {
                    let mut p = Preset { name: name.trim().to_string(), description: desc.clone(), values: values.clone(), builtin: false, path: None };
                    let exists = presets::dir().join(format!("{}.json", presets::file_stem(&p.name))).exists();
                    match p.save() {
                        Ok(path) => {
                            self.ok(format!("プリセット「{}」を{}しました: {}", p.name, if exists { "上書き保存" } else { "保存" }, path.display()));
                            self.user_presets = None;
                            keep = false;
                        }
                        Err(e) => self.err(format!("プリセットを保存できません: {e}")),
                    }
                }
                if ui.button("キャンセル").clicked() {
                    keep = false;
                }
                if values.is_empty() {
                    ui.colored_label(theme::WARN, "保存する変更がありません。先に設定を変更してください。");
                }
            });
        });
        ui.add_space(8.0);
        if keep {
            self.save_preset = Some((name, desc));
        }
    }

    /// Values a preset would capture: this profile's user-set DWORDs plus pending changes.
    fn preset_values(&self) -> Vec<(u32, u32)> {
        let mut map: std::collections::BTreeMap<u32, u32> = self
            .values
            .iter()
            .filter(|(_, v)| v.source == Source::ThisProfileUser && v.is_dword)
            .map(|(k, v)| (*k, v.value))
            .collect();
        for (id, p) in &self.pending {
            match p {
                Pending::Set(v) => {
                    map.insert(*id, *v);
                }
                Pending::Default => {
                    map.remove(id);
                }
            }
        }
        map.into_iter().collect()
    }

    fn load_preset(&mut self, p: Preset, tab: Tab) {
        let only_dlss = p.values.iter().all(|(id, _)| catalog::entry(*id).is_some_and(|e| e.page == Page::Dlss));
        self.nav = if only_dlss { Nav::Dlss } else { Nav::Manage3D };
        self.tab = tab;
        self.values_for = None;
        self.only_changed = false;
        if tab == Tab::Program {
            self.ensure_programs();
        }
        self.queued_preset = Some(p);
    }

    fn program_picker(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("カスタマイズするプログラム:");
            ui.add(egui::TextEdit::singleline(&mut self.program_filter).hint_text("名前や exe で検索").desired_width(220.0));
            ui.checkbox(&mut self.only_user_programs, "自分で追加したものだけ");
            if ui.button("追加…").on_hover_text("ゲームの .exe を選んで設定を作ります").clicked() {
                if let Some(path) = sys::pick_file("実行ファイル", &["exe"]) {
                    self.add_program(path);
                }
            }
            if let Some(i) = self.selected_program {
                let prof = self.programs.as_ref().and_then(|p| p.get(i)).cloned();
                if let Some(prof) = prof {
                    if !prof.predefined && ui.button("このプログラム設定を削除").clicked() {
                        self.delete_program(prof.handle);
                    }
                }
            }
        });
        let filter = self.program_filter.to_lowercase();
        let only_user = self.only_user_programs;
        let Some(list) = &self.programs else { return };
        let rows: Vec<usize> = list
            .iter()
            .enumerate()
            .filter(|(_, p)| !only_user || !p.predefined)
            .filter(|(_, p)| {
                filter.is_empty()
                    || p.name.to_lowercase().contains(&filter)
                    || p.apps.iter().any(|a| a.exe.to_lowercase().contains(&filter))
            })
            .map(|(i, _)| i)
            .collect();
        let mut clicked = None;
        egui::ScrollArea::vertical().id_salt("programs").max_height(150.0).auto_shrink([false, true]).show_rows(
            ui,
            18.0,
            rows.len(),
            |ui, range| {
                for &i in &rows[range] {
                    let p = &list[i];
                    let exe = p.apps.first().map(|a| a.exe.as_str()).unwrap_or("");
                    let text = format!("{}  ({exe}{})", p.name, if p.apps.len() > 1 { " 他" } else { "" });
                    if ui.selectable_label(self.selected_program == Some(i), text).clicked() {
                        clicked = Some(i);
                    }
                }
            },
        );
        ui.label(RichText::new(format!("{} 件", rows.len())).weak());
        if let Some(i) = clicked {
            if self.selected_program != Some(i) {
                self.selected_program = Some(i);
                self.values_for = None;
            }
        }
    }

    fn add_program(&mut self, path: PathBuf) {
        let Some(s) = &self.session else { return };
        match s.profile_for_exe(&path) {
            Ok(h) => {
                let name = s.profile_name(h).unwrap_or_default();
                self.programs = None;
                self.ensure_programs();
                self.selected_program = self.programs.as_ref().and_then(|l| l.iter().position(|p| p.name == name));
                self.values_for = None;
                self.ok(format!("「{name}」を選択しました"));
            }
            Err(e) => self.err(format!("プログラムを追加できません: {e}")),
        }
    }

    fn delete_program(&mut self, h: Handle) {
        if self.session.is_none() {
            return;
        }
        if !self.backed_up {
            if let Err(e) = self.make_backup("auto") {
                self.err(format!("バックアップに失敗したため中止しました: {e}"));
                return;
            }
            self.backed_up = true;
        }
        let s = self.session.as_ref().unwrap();
        match s.delete_profile(h).and_then(|_| s.save()) {
            Ok(()) => {
                self.programs = None;
                self.selected_program = None;
                self.values_for = None;
                self.ok("プログラム設定を削除しました");
            }
            Err(e) => self.err(format!("削除できません: {e}")),
        }
    }

    fn effective(&self, id: u32) -> Option<u32> {
        match self.pending.get(&id) {
            Some(Pending::Set(v)) => Some(*v),
            Some(Pending::Default) => default_of(id),
            None => match self.values.get(&id) {
                Some(v) if v.is_dword => Some(v.value),
                Some(_) => None,
                None => default_of(id),
            },
        }
    }

    fn source_label(&self, id: u32) -> (String, Color32) {
        if let Some(p) = self.pending.get(&id) {
            return match p {
                Pending::Set(_) => ("未適用".into(), theme::WARN),
                Pending::Default => ("既定に戻す(未適用)".into(), theme::WARN),
            };
        }
        match self.values.get(&id).map(|v| v.source) {
            Some(Source::ThisProfileUser) => ("変更済み".into(), theme::ACCENT),
            Some(Source::ThisProfilePredefined) => ("NVIDIA の推奨値".into(), theme::INFO),
            Some(Source::Global) => ("グローバルに従う".into(), theme::MUTED),
            Some(Source::Default) | None => ("既定値".into(), theme::MUTED),
        }
    }

    fn category_cards(&mut self, ui: &mut egui::Ui, page: Page) {
        let q = self.search.trim().to_lowercase();
        let mut shown = 0;
        for (ci, (cpage, title, ids)) in catalog::CATEGORIES.iter().enumerate() {
            if *cpage != page || (q.is_empty() && self.category.is_some_and(|c| c != ci)) {
                continue;
            }
            let entries: Vec<&'static Entry> = ids
                .iter()
                .filter_map(|id| catalog::entry(*id))
                .filter(|e| q.is_empty() || e.label.to_lowercase().contains(&q) || e.help.to_lowercase().contains(&q) || title.contains(&q))
                .filter(|e| !self.only_changed || self.is_changed(e))
                .collect();
            if entries.is_empty() {
                continue;
            }
            shown += entries.len();
            theme::card(ui, title, |ui| {
                for (i, e) in entries.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(2.0);
                    }
                    self.setting_row(ui, e);
                }
            });
        }
        if shown == 0 {
            ui.add_space(20.0);
            ui.label(RichText::new(if self.only_changed { "変更した項目はありません。" } else { "一致する設定がありません。" }).color(theme::MUTED));
        }
    }

    fn is_changed(&self, e: &Entry) -> bool {
        let ids: &[u32] = if matches!(e.kind, Kind::Aniso) { &[catalog::ANISO_MODE_LEVEL_ID, catalog::ANISO_MODE_SELECTOR_ID] } else { std::slice::from_ref(&e.id) };
        ids.iter().any(|id| self.pending.contains_key(id) || self.values.get(id).is_some_and(|v| v.source == Source::ThisProfileUser))
    }

    fn setting_row(&mut self, ui: &mut egui::Ui, e: &Entry) {
        let pending = self.pending.contains_key(&e.id) || (matches!(e.kind, Kind::Aniso) && self.pending.contains_key(&catalog::ANISO_MODE_SELECTOR_ID));
        let user = self.values.get(&e.id).is_some_and(|v| v.source == Source::ThisProfileUser);
        let fill = if pending { theme::CARD_PENDING } else if user { theme::CARD_HI } else { Color32::from_rgb(42, 46, 51) };
        egui::Frame::new().fill(fill).corner_radius(egui::CornerRadius::same(7)).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let left_w = (ui.available_width() - 530.0).max(220.0);
                ui.allocate_ui_with_layout(egui::vec2(left_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(left_w);
                    ui.label(RichText::new(e.label).strong().size(15.0).color(Color32::from_rgb(232, 236, 240)));
                    if !e.help.is_empty() {
                        ui.label(RichText::new(e.help).size(12.5).color(theme::MUTED));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_reset = user || pending;
                    if ui.add_enabled(can_reset, egui::Button::new("既定に戻す").small()).on_hover_text("この項目を NVIDIA の既定値に戻します").clicked() {
                        if user {
                            self.pending.insert(e.id, Pending::Default);
                            if matches!(e.kind, Kind::Aniso) {
                                self.pending.insert(catalog::ANISO_MODE_SELECTOR_ID, Pending::Default);
                            }
                        } else {
                            self.pending.remove(&e.id);
                            if matches!(e.kind, Kind::Aniso) {
                                self.pending.remove(&catalog::ANISO_MODE_SELECTOR_ID);
                            }
                        }
                    }
                    let (txt, col) = self.source_label(e.id);
                    ui.allocate_ui_with_layout(egui::vec2(132.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(132.0);
                        theme::badge(ui, &txt, col);
                    });
                    ui.allocate_ui_with_layout(egui::vec2(250.0, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(250.0);
                        self.entry_editor(ui, e);
                    });
                });
            });
        });
    }

    fn entry_editor(&mut self, ui: &mut egui::Ui, e: &Entry) {
        let width = 250.0;
        match e.kind {
            Kind::Choice(opts) => {
                let cur = self.effective(e.id);
                let text = match cur {
                    Some(v) => opts.iter().find(|o| o.0 == v).map(|o| o.1.to_string()).unwrap_or(format!("その他 (0x{v:X})")),
                    None => "(不明)".to_string(),
                };
                let mut chosen = None;
                egui::ComboBox::from_id_salt(("c", e.id)).width(width).selected_text(text).show_ui(ui, |ui| {
                    for (v, l) in opts {
                        if ui.selectable_label(cur == Some(*v), *l).clicked() {
                            chosen = Some(*v);
                        }
                    }
                });
                if let Some(v) = chosen {
                    self.pending.insert(e.id, Pending::Set(v));
                }
            }
            Kind::Number { min, max, zero, unit } => {
                let cur = self.effective(e.id).unwrap_or(0);
                let mut v = cur as u64;
                ui.horizontal(|ui| {
                    let z = zero.map(|z| z.to_string());
                    let unit = unit.to_string();
                    let dv = egui::DragValue::new(&mut v)
                        .range(min as u64..=max as u64)
                        .speed(1.0)
                        .custom_formatter(move |n, _| match &z {
                            Some(z) if n == 0.0 => z.clone(),
                            _ if unit.is_empty() => format!("{n:.0}"),
                            _ => format!("{n:.0} {unit}"),
                        })
                        .custom_parser(|t| t.trim().trim_end_matches(|c: char| !c.is_ascii_digit()).trim().parse::<f64>().ok().or(Some(0.0)));
                    ui.add_sized([width, 22.0], dv);
                });
                if v as u32 != cur {
                    self.pending.insert(e.id, Pending::Set(v as u32));
                }
            }
            Kind::Aniso => {
                let sel = self.effective(catalog::ANISO_MODE_SELECTOR_ID).unwrap_or(0) & 0xF;
                let lvl = self.effective(catalog::ANISO_MODE_LEVEL_ID).unwrap_or(1) & 0xFFFF;
                let current = if sel == 0 { 0 } else if lvl <= 1 { 1 } else { lvl };
                let opts: [(u32, &str); 6] =
                    [(0, "アプリケーション制御"), (1, "オフ"), (2, "2x"), (4, "4x"), (8, "8x"), (16, "16x")];
                let text = opts.iter().find(|o| o.0 == current).map(|o| o.1.to_string()).unwrap_or(format!("{current}x"));
                let mut chosen = None;
                egui::ComboBox::from_id_salt("aniso").width(width).selected_text(text).show_ui(ui, |ui| {
                    for (v, l) in opts {
                        if ui.selectable_label(current == v, l).clicked() {
                            chosen = Some(v);
                        }
                    }
                });
                if let Some(v) = chosen {
                    if v == 0 {
                        self.pending.insert(catalog::ANISO_MODE_SELECTOR_ID, Pending::Set(0));
                        self.pending.insert(catalog::ANISO_MODE_LEVEL_ID, Pending::Set(1));
                    } else {
                        self.pending.insert(catalog::ANISO_MODE_SELECTOR_ID, Pending::Set(1));
                        self.pending.insert(catalog::ANISO_MODE_LEVEL_ID, Pending::Set(v));
                    }
                }
            }
        }
    }

    fn all_settings_grid(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("絞り込み:");
            ui.text_edit_singleline(&mut self.all_filter);
        });
        let filter = self.all_filter.to_lowercase();
        egui::Grid::new("all").num_columns(4).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
            ui.label(RichText::new("設定名 (NVAPI)").strong());
            ui.label(RichText::new("値").strong());
            ui.label(RichText::new("状態").strong());
            ui.label("");
            ui.end_row();
            for def in SETTINGS {
                if !filter.is_empty() && !def.name.to_lowercase().contains(&filter) && !def.key.to_lowercase().contains(&filter) {
                    continue;
                }
                ui.label(def.name).on_hover_text(format!("{}  (ID 0x{:08X})", def.key, def.id));
                let val = self.values.get(&def.id);
                if val.is_some_and(|v| !v.is_dword) {
                    ui.label(val.and_then(|v| v.text.clone()).unwrap_or_else(|| "(文字列/バイナリ)".into()));
                } else if !def.values.is_empty() {
                    let cur = self.effective(def.id);
                    let text = match cur {
                        Some(v) => def.values.iter().find(|o| o.0 == v).map(|o| format!("{} (0x{v:X})", o.1)).unwrap_or(format!("0x{v:X}")),
                        None => "既定値".into(),
                    };
                    let mut chosen = None;
                    egui::ComboBox::from_id_salt(("a", def.id)).width(220.0).selected_text(text).show_ui(ui, |ui| {
                        for (v, l) in def.values {
                            if ui.selectable_label(cur == Some(*v), format!("{l} (0x{v:X})")).clicked() {
                                chosen = Some(*v);
                            }
                        }
                    });
                    if let Some(v) = chosen {
                        self.pending.insert(def.id, Pending::Set(v));
                    }
                } else {
                    let cur = self.effective(def.id);
                    let buf = self.hex_edit.entry(def.id).or_insert_with(|| cur.map(|v| format!("0x{v:X}")).unwrap_or_default());
                    let r = ui.add(egui::TextEdit::singleline(buf).desired_width(140.0).hint_text("既定値"));
                    if r.lost_focus() {
                        let t = buf.trim().to_string();
                        let parsed = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                            u32::from_str_radix(h, 16).ok()
                        } else {
                            t.parse::<u32>().ok()
                        };
                        if let Some(v) = parsed {
                            if Some(v) != cur {
                                self.pending.insert(def.id, Pending::Set(v));
                            }
                        }
                    }
                }
                let (txt, col) = self.source_label(def.id);
                ui.colored_label(col, txt);
                let is_user = val.is_some_and(|v| v.source == Source::ThisProfileUser);
                if ui.add_enabled(is_user || self.pending.contains_key(&def.id), egui::Button::new("既定に戻す").small()).clicked() {
                    if is_user {
                        self.pending.insert(def.id, Pending::Default);
                    } else {
                        self.pending.remove(&def.id);
                        self.hex_edit.remove(&def.id);
                    }
                }
                ui.end_row();
            }
        });
    }
}

fn default_of(id: u32) -> Option<u32> {
    SETTINGS.iter().find(|d| d.id == id).and_then(|d| d.default)
}

/// Human-readable value for a setting (curated label, header label, or hex).
fn value_text(id: u32, v: u32) -> String {
    if id == catalog::ANISO_MODE_SELECTOR_ID {
        return if v == 0 { "アプリケーション制御".into() } else { "上書きする".into() };
    }
    if id == catalog::ANISO_MODE_LEVEL_ID {
        return if v <= 1 { "オフ".into() } else { format!("{v}x") };
    }
    if let Some(e) = catalog::entry(id) {
        match e.kind {
            Kind::Choice(opts) => {
                if let Some(o) = opts.iter().find(|o| o.0 == v) {
                    return o.1.to_string();
                }
            }
            Kind::Number { zero, unit, .. } => {
                return match zero {
                    Some(z) if v == 0 => z.to_string(),
                    _ => format!("{v} {unit}").trim().to_string(),
                };
            }
            Kind::Aniso => {}
        }
    }
    SETTINGS
        .iter()
        .find(|d| d.id == id)
        .and_then(|d| d.values.iter().find(|o| o.0 == v).map(|o| o.1.to_string()))
        .unwrap_or(format!("0x{v:X}"))
}

fn setting_title(id: u32) -> String {
    catalog::ENTRIES
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.label.to_string())
        .or_else(|| SETTINGS.iter().find(|d| d.id == id).map(|d| d.name.to_string()))
        .unwrap_or(format!("0x{id:08X}"))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                match &self.status {
                    Some((m, true)) => {
                        ui.colored_label(theme::ERR, m);
                    }
                    Some((m, false)) => {
                        ui.colored_label(theme::ACCENT, m);
                    }
                    None => {
                        ui.label(RichText::new("準備完了").weak());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} {}", crate::APP_NAME, crate::APP_VERSION)).weak());
                    if !self.admin && ui.small_button("管理者として再起動").clicked() {
                        if sys::relaunch_as_admin() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                });
            });
        });

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(220.0)
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(12, 8)))
            .show(ui, |ui| self.nav_ui(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(22, 14)))
            .show(ui, |ui| {
            self.pending_restore_ui(ui);
            if self.nav == Nav::Driver {
                let (gpu, cur, admin) = (self.gpu_name(), self.current_driver(), self.admin);
                let req = self.drv.ui(ui, &gpu, &cur, admin);
                self.handle_driver_request(req);
                return;
            }
            if let Some(e) = self.load_error.clone() {
                if self.nav != Nav::Info && self.nav != Nav::Presets {
                    ui.colored_label(Color32::LIGHT_RED, format!("ドライバ設定にアクセスできません: {e}"));
                    return;
                }
            }
            match self.nav {
                Nav::Info => self.info_ui(ui),
                Nav::Manage3D => self.settings_ui(ui, Page::Manage3D),
                Nav::Dlss => self.settings_ui(ui, Page::Dlss),
                Nav::Presets => self.presets_ui(ui),
                Nav::Backup => self.backup_ui(ui),
                Nav::Driver => {}
            }
        });
    }
}
