use crate::catalog::{self, Entry, Kind, Page};
use crate::driver_ui::{DriverPage, Request};
use crate::drs::{self, GpuInfo, ProfileInfo, Session, SettingValue, Source};
use crate::nvapi::Handle;
use crate::settings_db::SETTINGS;
use crate::sys;
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nav {
    Info,
    Manage3D,
    Dlss,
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
        ui.add_space(6.0);
        ui.heading("タスクを選択");
        ui.separator();
        ui.label(RichText::new("システム").strong());
        ui.selectable_value(&mut self.nav, Nav::Info, "    GPU とドライバの情報");
        ui.add_space(6.0);
        ui.label(RichText::new("3D 設定").strong());
        ui.selectable_value(&mut self.nav, Nav::Manage3D, "    3D 設定の管理");
        ui.selectable_value(&mut self.nav, Nav::Dlss, "    DLSS オーバーライド");
        ui.add_space(6.0);
        ui.label(RichText::new("ドライバ").strong());
        ui.selectable_value(&mut self.nav, Nav::Driver, "    ドライバの管理");
        ui.add_space(6.0);
        ui.label(RichText::new("ツール").strong());
        ui.selectable_value(&mut self.nav, Nav::Backup, "    設定のバックアップと復元");
    }

    fn info_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("GPU とドライバの情報");
        ui.add_space(8.0);
        match &self.info {
            Ok(info) => {
                egui::Grid::new("info").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                    ui.label("ドライバのバージョン");
                    ui.label(RichText::new(&info.driver_version).strong());
                    ui.end_row();
                    ui.label("ブランチ");
                    ui.label(&info.branch);
                    ui.end_row();
                    for (i, (name, kb)) in info.gpus.iter().enumerate() {
                        ui.label(format!("GPU {}", i + 1));
                        ui.label(format!("{name}  ({:.1} GB)", *kb as f64 / 1024.0 / 1024.0));
                        ui.end_row();
                    }
                    ui.label("グローバルプロファイル");
                    ui.label(&self.global_name);
                    ui.end_row();
                    ui.label("管理者権限");
                    ui.label(if self.admin { "あり" } else { "なし" });
                    ui.end_row();
                });
            }
            Err(e) => {
                ui.colored_label(Color32::LIGHT_RED, e);
            }
        }
        ui.add_space(16.0);
        ui.label(
            "このアプリは NVIDIA の公開 API(NVAPI)を通じて、ドライバ内の 3D 設定を読み書きします。\
             旧 NVIDIA コントロールパネルと同じ設定ストアを使うため、ここで変えた値はゲームにそのまま効きます。",
        );
    }

    fn backup_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("設定のバックアップと復元");
        ui.label("3D 設定(全プロファイル)をファイルに保存し、あとで戻せます。設定を初めて適用するときは自動でもバックアップします。");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("今すぐバックアップ").clicked() {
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
        ui.add_space(8.0);
        ui.separator();
        let mut restore = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.backups.is_empty() {
                ui.label("バックアップはまだありません。");
            }
            for b in &self.backups {
                ui.horizontal(|ui| {
                    ui.label(b.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default());
                    if ui.small_button("この時点に戻す").clicked() {
                        restore = Some(b.clone());
                    }
                });
            }
        });
        if let Some(p) = restore {
            self.restore_from(p);
        }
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
        if page == Page::Manage3D {
            ui.heading("3D 設定の管理");
            ui.label("グローバル設定はすべてのゲームに、プログラム設定は指定したゲームだけに使われます。");
        } else {
            ui.heading("DLSS オーバーライド");
            ui.label("DLSS 対応ゲームで、使う DLSS のモデルやモードをドライバ側から上書きします。グローバルでもプログラム別でも設定できます。");
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let mut tab = self.tab;
            ui.selectable_value(&mut tab, Tab::Global, "グローバル設定");
            ui.selectable_value(&mut tab, Tab::Program, "プログラム設定");
            if tab != self.tab {
                self.tab = tab;
                self.values_for = None;
            }
        });
        ui.separator();

        if self.tab == Tab::Program {
            self.ensure_programs();
            self.program_picker(ui);
            ui.separator();
        }

        let Some(p) = self.current_profile() else {
            if self.tab == Tab::Program {
                ui.label("上の一覧からプログラムを選ぶか、「追加…」で実行ファイルを選んでください。");
            }
            return;
        };
        if self.values_for != Some(p) {
            self.load_values(p);
        }

        let footer_h = 44.0;
        let avail = ui.available_height() - footer_h;
        egui::ScrollArea::both().max_height(avail.max(100.0)).auto_shrink([false, false]).show(ui, |ui| {
            if self.show_all && page == Page::Manage3D {
                self.all_settings_grid(ui);
            } else {
                self.curated_grid(ui, page);
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            if page == Page::Manage3D {
                ui.checkbox(&mut self.show_all, "すべての設定を表示(詳細・英語名)");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n = self.pending.len();
                if ui.add_enabled(n > 0, egui::Button::new(format!("適用 ({n})"))).clicked() {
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
                Pending::Set(_) => ("未適用の変更".into(), Color32::from_rgb(240, 190, 60)),
                Pending::Default => ("既定値に戻す(未適用)".into(), Color32::from_rgb(240, 190, 60)),
            };
        }
        match self.values.get(&id).map(|v| v.source) {
            Some(Source::ThisProfileUser) => ("変更済み".into(), Color32::from_rgb(118, 185, 0)),
            Some(Source::ThisProfilePredefined) => ("NVIDIA の推奨値".into(), Color32::GRAY),
            Some(Source::Global) => ("グローバル設定を使用".into(), Color32::GRAY),
            Some(Source::Default) | None => ("既定値".into(), Color32::GRAY),
        }
    }

    fn curated_grid(&mut self, ui: &mut egui::Ui, page: Page) {
        egui::Grid::new(("curated", page as u8)).num_columns(4).striped(true).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label(RichText::new("機能").strong());
            ui.label(RichText::new("設定").strong());
            ui.label(RichText::new("状態").strong());
            ui.label("");
            ui.end_row();
            for e in catalog::ENTRIES.iter().filter(|e| e.page == page) {
                let resp = ui.label(e.label);
                if !e.help.is_empty() {
                    resp.on_hover_text(e.help);
                }
                self.entry_editor(ui, e);
                let (txt, col) = self.source_label(e.id);
                ui.colored_label(col, txt);
                let is_user = self.values.get(&e.id).is_some_and(|v| v.source == Source::ThisProfileUser)
                    || self.pending.contains_key(&e.id);
                if ui.add_enabled(is_user, egui::Button::new("既定に戻す").small()).on_hover_text("この項目を NVIDIA の既定値に戻します").clicked() {
                    if self.values.get(&e.id).is_some_and(|v| v.source == Source::ThisProfileUser) {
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
                ui.end_row();
            }
        });
    }

    fn entry_editor(&mut self, ui: &mut egui::Ui, e: &Entry) {
        let width = 260.0;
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
                    ui.add_sized([width * 0.6, 20.0], dv);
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
                        ui.colored_label(Color32::LIGHT_RED, m);
                    }
                    Some((m, false)) => {
                        ui.colored_label(Color32::from_rgb(118, 185, 0), m);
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

        egui::Panel::left("nav").resizable(false).exact_size(230.0).show(ui, |ui| self.nav_ui(ui));

        egui::CentralPanel::default().show(ui, |ui| {
            self.pending_restore_ui(ui);
            if self.nav == Nav::Driver {
                let (gpu, cur, admin) = (self.gpu_name(), self.current_driver(), self.admin);
                let req = self.drv.ui(ui, &gpu, &cur, admin);
                self.handle_driver_request(req);
                return;
            }
            if let Some(e) = self.load_error.clone() {
                if self.nav != Nav::Info {
                    ui.colored_label(Color32::LIGHT_RED, format!("ドライバ設定にアクセスできません: {e}"));
                    return;
                }
            }
            match self.nav {
                Nav::Info => self.info_ui(ui),
                Nav::Manage3D => self.settings_ui(ui, Page::Manage3D),
                Nav::Dlss => self.settings_ui(ui, Page::Dlss),
                Nav::Backup => self.backup_ui(ui),
                Nav::Driver => {}
            }
        });
    }
}
