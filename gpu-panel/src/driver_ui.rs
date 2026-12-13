//! "ドライバの管理" page: list, download, verify, install, Windows Update block.

use crate::driver::{self, DriverEntry, Progress, Target};
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

type ListResult = Result<(Target, Vec<DriverEntry>), String>;

#[derive(Default)]
pub struct JobState {
    pub running: bool,
    pub step: String,
    pub log: Vec<(String, bool)>,
    pub finished: Option<bool>,
}

pub struct DriverPage {
    list: Option<ListResult>,
    loading: Option<Arc<Mutex<Option<ListResult>>>>,
    show_grd: bool,
    show_studio: bool,
    selected: Option<usize>,
    clean: bool,
    light: bool,
    keep_hdaudio: bool,
    keep_physx: bool,
    restore_point: bool,
    confirm: bool,
    job: Arc<Mutex<JobState>>,
    progress: Arc<Progress>,
    wu_block: Option<bool>,
    seven_zip: Option<PathBuf>,
    pub preselect: Option<usize>,
}

/// What the page asks the app to do (things needing the DRS session).
pub enum Request {
    None,
    BackupThenInstall { entry: DriverEntry, opts: InstallOpts },
    RelaunchAdmin,
}

#[derive(Clone)]
pub struct InstallOpts {
    pub clean: bool,
    pub light: bool,
    pub keep: Vec<&'static str>,
    pub restore_point: bool,
    pub download_only: bool,
}

impl DriverPage {
    pub fn new() -> Self {
        Self {
            list: None,
            loading: None,
            show_grd: true,
            show_studio: true,
            selected: None,
            clean: false,
            light: false,
            keep_hdaudio: true,
            keep_physx: false,
            restore_point: true,
            confirm: false,
            job: Arc::new(Mutex::new(JobState::default())),
            progress: Arc::new(Progress::default()),
            wu_block: None,
            seven_zip: driver::find_7zip(),
            preselect: None,
        }
    }

    fn start_loading(&mut self, gpu_name: String) {
        let slot = Arc::new(Mutex::new(None));
        self.loading = Some(slot.clone());
        std::thread::spawn(move || {
            #[cfg(not(windows))]
            let r: ListResult = {
                let _ = &gpu_name;
                Ok((
                    Target { gpu: "GeForce RTX 5080".into(), pfid: 1065, os_id: 135, os_name: "Windows 11".into() },
                    driver::mock_list(),
                ))
            };
            #[cfg(windows)]
            let r: ListResult = driver::resolve_target(&gpu_name, driver::windows_build())
                .and_then(|t| driver::fetch_list(&t, 40).map(|l| (t, l)));
            *slot.lock().unwrap() = Some(r);
        });
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu_name: &str, current: &str, admin: bool) -> Request {
        let mut req = Request::None;
        ui.heading("ドライバの管理");
        ui.label("NVIDIA 公式サイトから、この GPU 向けのドライバ一覧を取得し、更新や以前の版への切り替え(ダウングレード)ができます。");
        ui.add_space(4.0);

        if self.list.is_none() && self.loading.is_none() {
            self.start_loading(gpu_name.to_string());
        }
        let finished = self.loading.as_ref().map(|slot| slot.lock().unwrap().take());
        match finished {
            Some(Some(r)) => {
                self.list = Some(r);
                self.loading = None;
                self.selected = self.preselect.take();
            }
            Some(None) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)),
            None => {}
        }
        if self.wu_block.is_none() {
            self.wu_block = Some(driver::wu_driver_block());
        }

        ui.horizontal(|ui| {
            ui.label(format!("インストール済み: {current}"));
            ui.separator();
            if let Some(Ok((t, _))) = &self.list {
                ui.label(format!("{} / {}", t.gpu, t.os_name));
            }
            if ui.add_enabled(self.loading.is_none(), egui::Button::new("再取得")).clicked() {
                self.list = None;
            }
            if self.loading.is_some() {
                ui.spinner();
                ui.label("取得中…");
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_grd, "Game Ready");
            ui.checkbox(&mut self.show_studio, "Studio");
        });
        ui.separator();

        let entries: Vec<(usize, DriverEntry)> = match &self.list {
            Some(Ok((_, l))) => l
                .iter()
                .cloned()
                .enumerate()
                .filter(|(_, e)| if e.kind.is_studio() { self.show_studio } else { self.show_grd })
                .collect(),
            Some(Err(e)) => {
                ui.colored_label(Color32::LIGHT_RED, e);
                Vec::new()
            }
            None => Vec::new(),
        };
        let cur_key = driver::version_key(current);
        let newest_grd = entries.iter().find(|(_, e)| !e.kind.is_studio()).map(|(_, e)| e.version.clone());
        let newest_sd = entries.iter().find(|(_, e)| e.kind.is_studio()).map(|(_, e)| e.version.clone());

        egui::ScrollArea::vertical().id_salt("drivers").max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("drv").num_columns(6).striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                for h in ["バージョン", "種類", "公開日", "サイズ", "状態", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, e) in &entries {
                    let sel = self.selected == Some(*i);
                    if ui.selectable_label(sel, RichText::new(&e.version).strong()).on_hover_text(&e.name).clicked() {
                        self.selected = Some(*i);
                        self.confirm = false;
                    }
                    ui.label(e.kind.label());
                    ui.label(&e.date);
                    ui.label(&e.size);
                    let k = driver::version_key(&e.version);
                    let mut tags = Vec::new();
                    if k == cur_key {
                        tags.push(("インストール済み", Color32::from_rgb(118, 185, 0)));
                    } else if k > cur_key {
                        tags.push(("新しい", Color32::from_rgb(120, 170, 255)));
                    } else {
                        tags.push(("古い", Color32::GRAY));
                    }
                    if Some(&e.version) == newest_grd.as_ref() && !e.kind.is_studio() {
                        tags.push(("最新 Game Ready", Color32::from_rgb(240, 190, 60)));
                    }
                    if Some(&e.version) == newest_sd.as_ref() && e.kind.is_studio() {
                        tags.push(("最新 Studio", Color32::from_rgb(240, 190, 60)));
                    }
                    ui.horizontal(|ui| {
                        for (t, c) in tags {
                            ui.colored_label(c, t);
                        }
                    });
                    if ui.small_button("選択").clicked() {
                        self.selected = Some(*i);
                        self.confirm = false;
                    }
                    ui.end_row();
                }
            });
        });
        ui.separator();

        let selected = self.selected.and_then(|i| match &self.list {
            Some(Ok((_, l))) => l.get(i).cloned(),
            _ => None,
        });
        let running = self.job.lock().unwrap().running;

        if let Some(e) = selected {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}  {}", e.version, e.kind.label())).strong().size(16.0));
                if let Some(pdf) = &e.pdf {
                    if ui.link("リリースノート (PDF)").clicked() {
                        crate::sys::open_url(pdf);
                    }
                }
            });
            egui::ScrollArea::vertical().id_salt("notes").max_height(110.0).show(ui, |ui| {
                ui.label(if e.notes.is_empty() { "(リリースノートの要約はありません)" } else { &e.notes });
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.restore_point, "復元ポイントを作る");
                ui.checkbox(&mut self.clean, "クリーンインストール")
                    .on_hover_text("以前のドライバ設定を消してから入れます。3D 設定はこのアプリが事前にバックアップし、再起動後に戻せます。旧コントロールパネルも消えます。");
                let has7z = self.seven_zip.is_some();
                ui.add_enabled_ui(has7z, |ui| {
                    ui.checkbox(&mut self.light, "軽量インストール(実験的)")
                        .on_hover_text("NVIDIA App などを入れず、ドライバ本体と選んだ部品だけを入れます。7-Zip が必要です。");
                });
                if !has7z {
                    ui.label(RichText::new("(軽量インストールには 7-Zip が必要)").weak());
                }
            });
            if self.light {
                ui.horizontal(|ui| {
                    ui.label("    一緒に入れる部品:");
                    ui.checkbox(&mut self.keep_hdaudio, "HD オーディオ(HDMI/DP の音声)");
                    ui.checkbox(&mut self.keep_physx, "PhysX");
                });
            }
            ui.add_space(4.0);
            if !admin {
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::from_rgb(240, 190, 60), "インストールには管理者権限が必要です。");
                    if ui.button("管理者として再起動").clicked() {
                        req = Request::RelaunchAdmin;
                    }
                });
            }
            let opts = |download_only: bool, s: &Self| InstallOpts {
                clean: s.clean,
                light: s.light,
                keep: {
                    let mut v = Vec::new();
                    if s.keep_hdaudio {
                        v.push("HDAudio");
                    }
                    if s.keep_physx {
                        v.push("PhysX");
                    }
                    v
                },
                restore_point: s.restore_point,
                download_only,
            };
            ui.horizontal(|ui| {
                if !self.confirm {
                    let verb = if driver::version_key(&e.version) < cur_key { "ダウングレード" } else { "インストール" };
                    if ui.add_enabled(!running && admin, egui::Button::new(format!("{} {verb}…", e.version))).clicked() {
                        self.confirm = true;
                    }
                } else {
                    ui.colored_label(Color32::from_rgb(240, 190, 60), "画面が数回暗転します。作業中のゲームなどを閉じてから進めてください。");
                    if ui.add_enabled(!running, egui::Button::new(RichText::new("実行する").strong())).clicked() {
                        self.confirm = false;
                        req = Request::BackupThenInstall { entry: e.clone(), opts: opts(false, self) };
                    }
                    if ui.button("やめる").clicked() {
                        self.confirm = false;
                    }
                }
                if ui.add_enabled(!running, egui::Button::new("ダウンロードのみ")).clicked() {
                    req = Request::BackupThenInstall { entry: e.clone(), opts: opts(true, self) };
                }
                if running && ui.button("キャンセル").clicked() {
                    self.progress.cancel.store(true, Ordering::Relaxed);
                }
            });
        } else if matches!(self.list, Some(Ok(_))) {
            ui.label("一覧からバージョンを選んでください。");
        }

        self.job_ui(ui);

        ui.separator();
        ui.horizontal(|ui| {
            let mut on = self.wu_block.unwrap_or(false);
            let resp = ui.add_enabled(admin, egui::Checkbox::new(&mut on, "Windows Update でドライバを自動更新させない"));
            resp.on_hover_text(
                "グループポリシー「Windows Update でドライバーを含めない」(ExcludeWUDriversInQualityUpdate)を設定します。ダウングレードした版が勝手に戻されるのを防ぎます。完全には止まらない場合もあります。",
            );
            if Some(on) != self.wu_block {
                match driver::set_wu_driver_block(on) {
                    Ok(()) => self.wu_block = Some(driver::wu_driver_block()),
                    Err(err) => {
                        self.job.lock().unwrap().log.push((format!("Windows Update 設定を変更できません: {err}"), true));
                    }
                }
            }
        });
        req
    }

    fn job_ui(&self, ui: &mut egui::Ui) {
        let job = self.job.lock().unwrap();
        if job.log.is_empty() && !job.running {
            return;
        }
        ui.separator();
        if job.running {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(&job.step);
            });
            let total = self.progress.total.load(Ordering::Relaxed);
            let done = self.progress.done.load(Ordering::Relaxed);
            if total > 0 && done < total {
                ui.add(egui::ProgressBar::new(done as f32 / total as f32).text(format!(
                    "{:.0} / {:.0} MB",
                    done as f64 / 1_048_576.0,
                    total as f64 / 1_048_576.0
                )));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
        }
        egui::ScrollArea::vertical().id_salt("joblog").max_height(90.0).stick_to_bottom(true).show(ui, |ui| {
            for (l, err) in &job.log {
                if *err {
                    ui.colored_label(Color32::LIGHT_RED, l);
                } else {
                    ui.label(l);
                }
            }
        });
    }

    /// Runs download → verify → (light) → install on a worker thread.
    pub fn start_job(&mut self, e: DriverEntry, o: InstallOpts, backup: Option<PathBuf>, old_version: String) {
        let job = self.job.clone();
        let prog = self.progress.clone();
        prog.cancel.store(false, Ordering::Relaxed);
        {
            let mut j = job.lock().unwrap();
            *j = JobState { running: true, step: "準備中".into(), ..Default::default() };
            if let Some(b) = &backup {
                j.log.push((format!("3D 設定をバックアップしました: {}", b.display()), false));
            }
        }
        std::thread::spawn(move || {
            let log = |msg: String, err: bool| job.lock().unwrap().log.push((msg, err));
            let step = |msg: &str| job.lock().unwrap().step = msg.to_string();
            let result = (|| -> Result<String, String> {
                if o.restore_point && !o.download_only {
                    step("復元ポイントを作成中…");
                    match driver::create_restore_point(&format!("GPU Panel: before driver {}", e.version)) {
                        Ok(()) => log("復元ポイントを作成しました".into(), false),
                        Err(err) => log(
                            format!("復元ポイントを作成できませんでした(続行します。Windows は24時間に1回までに制限している場合があります): {err}"),
                            true,
                        ),
                    }
                }
                let file = e.url.rsplit('/').next().unwrap_or("driver.exe").to_string();
                let dest = driver::download_dir().join(&file);
                if dest.exists() && driver::verify_signature(&dest).is_ok() {
                    log(format!("ダウンロード済みのファイルを使います: {}", dest.display()), false);
                } else {
                    step(&format!("{} をダウンロード中…", e.version));
                    driver::download(&e.url, &dest, &prog)?;
                    log(format!("ダウンロードしました: {}", dest.display()), false);
                }
                step("デジタル署名を確認中…");
                let signer = driver::verify_signature(&dest).map_err(|err| {
                    let _ = std::fs::remove_file(&dest);
                    err
                })?;
                log(format!("署名を確認しました: {signer}"), false);
                if o.download_only {
                    return Ok(format!("ダウンロードのみ完了しました: {}", dest.display()));
                }
                let setup = if o.light {
                    step("軽量インストール用に展開中…");
                    let s = driver::prepare_light(&dest, &o.keep)?;
                    log(format!("不要な部品を除きました(残した部品: Display.Driver {})", o.keep.join(" ")), false);
                    s
                } else {
                    dest.clone()
                };
                if o.clean {
                    if let Some(b) = &backup {
                        let marker = crate::sys::data_dir().join("pending-restore.txt");
                        let _ = std::fs::write(&marker, format!("{}\n{}", b.display(), old_version));
                    }
                }
                step("インストール中…(数分かかります。画面が暗転することがあります)");
                let code = driver::run_installer(&setup, o.clean)?;
                if code == 0 {
                    Ok(format!("{} のインストールが完了しました。PC を再起動してください。", e.version))
                } else {
                    Err(format!("インストーラが終了コード {code} で終わりました。再起動が必要な場合や失敗の場合があります。"))
                }
            })();
            let mut j = job.lock().unwrap();
            j.running = false;
            j.step.clear();
            match result {
                Ok(m) => {
                    j.log.push((m, false));
                    j.finished = Some(true);
                }
                Err(m) => {
                    j.log.push((m, true));
                    j.finished = Some(false);
                }
            }
        });
    }
}
