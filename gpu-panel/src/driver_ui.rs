//! "ドライバの管理" page: list, download, verify, install, Windows Update block.

use crate::driver::{self, Basis, DriverEntry, Progress, Purpose, Target};
use crate::theme;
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
    purpose: Purpose,
    query: String,
    scroll_to_install: bool,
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
            purpose: Purpose::Stable,
            query: String::new(),
            scroll_to_install: false,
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
        if self.list.is_none() && self.loading.is_none() {
            self.start_loading(gpu_name.to_string());
        }
        let finished = self.loading.as_ref().map(|slot| slot.lock().unwrap().take());
        match finished {
            Some(Some(r)) => {
                self.list = Some(r);
                self.loading = None;
                self.selected = self.preselect.take();
                self.scroll_to_install = self.selected.is_some();
            }
            Some(None) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)),
            None => {}
        }
        if self.wu_block.is_none() {
            self.wu_block = Some(driver::wu_driver_block());
        }

        egui::ScrollArea::vertical().id_salt("drvpage").auto_shrink([false, false]).show(ui, |ui| {
            theme::page_header(
                ui,
                "ドライバの管理",
                "NVIDIA 公式サイトからこの GPU 向けのドライバ一覧を取得し、おすすめの版を探して更新・ダウングレードできます。",
            );
            self.summary_card(ui, current);
            if let Some(Err(e)) = &self.list {
                theme::card(ui, "", |ui| {
                    ui.colored_label(theme::ERR, e);
                });
            }
            self.reco_card(ui, current);
            self.list_card(ui, current);
            self.install_card(ui, current, admin, &mut req);
            self.job_ui(ui);
            self.wu_card(ui, admin);
        });
        req
    }

    fn entries(&self) -> &[DriverEntry] {
        match &self.list {
            Some(Ok((_, l))) => l,
            _ => &[],
        }
    }

    fn select(&mut self, i: usize) {
        self.selected = Some(i);
        self.confirm = false;
        self.scroll_to_install = true;
    }

    fn summary_card(&mut self, ui: &mut egui::Ui, current: &str) {
        theme::card(ui, "", |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("インストール済み").color(theme::MUTED));
                    ui.label(RichText::new(current).size(22.0).strong().color(Color32::WHITE));
                });
                ui.add_space(30.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("対象").color(theme::MUTED));
                    match &self.list {
                        Some(Ok((t, _))) => ui.label(RichText::new(format!("{} / {}", t.gpu, t.os_name)).size(16.0)),
                        _ => ui.label("—"),
                    };
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(self.loading.is_none(), egui::Button::new("一覧を再取得")).clicked() {
                        self.list = None;
                    }
                    if self.loading.is_some() {
                        ui.label("取得中…");
                        ui.spinner();
                    } else if let Some(Ok((_, l))) = &self.list {
                        let cur = driver::version_key(current);
                        let newer = l.iter().filter(|e| !e.kind.is_studio() && driver::version_key(&e.version) > cur).count();
                        if newer > 0 {
                            ui.label(RichText::new(format!("● 新しい Game Ready が {newer} 件あります")).color(theme::INFO).strong());
                        } else {
                            ui.label(RichText::new("● 最新の Game Ready を使用中").color(theme::ACCENT).strong());
                        }
                    }
                });
            });
        });
    }

    fn reco_card(&mut self, ui: &mut egui::Ui, current: &str) {
        if !matches!(self.list, Some(Ok(_))) {
            return;
        }
        let today = chrono::Local::now().date_naive();
        let recos = driver::recommend(self.entries(), self.purpose, current, today);
        let mut pick = None;
        theme::card(ui, "最適なバージョンを探す", |ui| {
            ui.horizontal(|ui| {
                ui.label("目的:");
                for p in [Purpose::Stable, Purpose::Latest, Purpose::Creator] {
                    ui.selectable_value(&mut self.purpose, p, p.label());
                }
            });
            ui.label(
                RichText::new(match self.purpose {
                    Purpose::Stable => "公開から十分に日数が経ち、短期間で差し替えられていない版を高く評価します。",
                    Purpose::Latest => "新しい Game Ready ほど高く評価します。新作ゲームを遊ぶとき向けです。",
                    Purpose::Creator => "Studio ドライバの中から、公開後しばらく経った新しめの版を高く評価します。",
                })
                .color(theme::MUTED),
            );
            ui.add_space(6.0);
            if recos.is_empty() {
                let undated = self.entries().iter().filter(|e| driver::parse_date(&e.date).is_none()).count();
                if undated > 0 {
                    ui.colored_label(theme::WARN, format!("{undated} 件の公開日を読み取れなかったため評価できませんでした(日付の形式: 「{}」)。", self.entries()[0].date));
                } else {
                    ui.label("この目的に合うドライバが一覧にありません。");
                }
            }
            let list = self.entries().to_vec();
            for (rank, r) in recos.iter().take(3).enumerate() {
                let e = &list[r.index];
                let fill = if rank == 0 { theme::CARD_HI } else { Color32::from_rgb(42, 46, 51) };
                theme::card_frame(fill).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}位", rank + 1)).size(15.0).color(if rank == 0 { theme::ACCENT } else { theme::MUTED }));
                        ui.label(RichText::new(&e.version).size(19.0).strong().color(Color32::WHITE));
                        theme::badge(ui, e.kind.label(), if e.kind.is_studio() { theme::INFO } else { theme::ACCENT });
                        ui.label(RichText::new(format!("スコア {}", r.score)).color(theme::MUTED))
                            .on_hover_text("公開日と種類だけから計算した目安です。性能や不具合の実測値ではありません。");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(theme::primary_button("この版を選ぶ")).clicked() {
                                pick = Some(r.index);
                            }
                            if ui.button("評判を検索").on_hover_text("ブラウザで、この版の不具合報告や評判を検索します").clicked() {
                                crate::sys::open_url(&format!(
                                    "https://www.google.com/search?q=NVIDIA+driver+{}+issues+feedback",
                                    e.version
                                ));
                            }
                        });
                    });
                    for (basis, text) in &r.reasons {
                        ui.horizontal_wrapped(|ui| {
                            let (t, c) = match basis {
                                Basis::Fact => ("事実", theme::ACCENT),
                                Basis::Inference => ("推測", theme::WARN),
                                Basis::Source => ("出典", theme::INFO),
                            };
                            theme::badge(ui, t, c);
                            ui.label(text);
                        });
                    }
                });
                ui.add_space(6.0);
            }
            ui.label(
                RichText::new(
                    "評価に使っているのは公開日・種類・次の版までの日数だけです。ドライバの版ごとの性能(FPS)や不具合率を GPU 別にまとめた公開データは見つかっていないため、性能は評価に含めていません。\
                     出典: NVIDIA「Studio Drivers」紹介記事 (nvidia.com/geforce/news/creator-ready-drivers-supercharge-creative-apps)。",
                )
                .small()
                .color(theme::MUTED),
            );
        });
        if let Some(i) = pick {
            self.select(i);
        }
    }

    fn list_card(&mut self, ui: &mut egui::Ui, current: &str) {
        if !matches!(self.list, Some(Ok(_))) {
            return;
        }
        let cur_key = driver::version_key(current);
        let mut pick = None;
        theme::card(ui, "すべてのバージョン", |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("バージョンやゲーム名で検索(リリースノートの内容も対象)")
                        .desired_width(360.0),
                );
                if !self.query.is_empty() && ui.small_button("クリア").clicked() {
                    self.query.clear();
                }
                ui.separator();
                ui.checkbox(&mut self.show_grd, "Game Ready");
                ui.checkbox(&mut self.show_studio, "Studio");
            });
            let all = self.entries();
            let entries: Vec<(usize, &DriverEntry)> = all
                .iter()
                .enumerate()
                .filter(|(_, e)| if e.kind.is_studio() { self.show_studio } else { self.show_grd })
                .filter(|(_, e)| driver::matches_query(e, &self.query))
                .collect();
            let newest_grd = all.iter().find(|e| !e.kind.is_studio()).map(|e| e.version.clone());
            let newest_sd = all.iter().find(|e| e.kind.is_studio()).map(|e| e.version.clone());
            ui.label(RichText::new(format!("{} 件", entries.len())).small().color(theme::MUTED));
            {
                egui::Grid::new("drv").num_columns(5).striped(true).spacing([22.0, 6.0]).show(ui, |ui| {
                    for h in ["バージョン", "種類", "公開日", "サイズ", "状態"] {
                        ui.label(RichText::new(h).color(theme::MUTED));
                    }
                    ui.end_row();
                    for (i, e) in &entries {
                        let sel = self.selected == Some(*i);
                        if ui.selectable_label(sel, RichText::new(&e.version).strong()).on_hover_text("クリックで選択").clicked() {
                            pick = Some(*i);
                        }
                        ui.label(e.kind.label());
                        ui.label(driver::parse_date(&e.date).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or(e.date.clone()));
                        ui.label(&e.size);
                        ui.horizontal(|ui| {
                            let k = driver::version_key(&e.version);
                            if k == cur_key {
                                theme::badge(ui, "インストール済み", theme::ACCENT);
                            } else if k > cur_key {
                                theme::badge(ui, "新しい", theme::INFO);
                            } else {
                                theme::badge(ui, "古い", theme::MUTED);
                            }
                            if (Some(&e.version) == newest_grd.as_ref() && !e.kind.is_studio())
                                || (Some(&e.version) == newest_sd.as_ref() && e.kind.is_studio())
                            {
                                theme::badge(ui, "最新", theme::WARN);
                            }
                        });
                        ui.end_row();
                    }
                });
            }
        });
        if let Some(i) = pick {
            self.select(i);
        }
    }

    fn install_card(&mut self, ui: &mut egui::Ui, current: &str, admin: bool, req: &mut Request) {
        let selected = self.selected.and_then(|i| self.entries().get(i).cloned());
        let Some(e) = selected else {
            if matches!(self.list, Some(Ok(_))) {
                theme::card(ui, "インストール", |ui| {
                    ui.label(RichText::new("上のおすすめか一覧からバージョンを選んでください。").color(theme::MUTED));
                });
            }
            return;
        };
        let running = self.job.lock().unwrap().running;
        let cur_key = driver::version_key(current);
        let resp = theme::card(ui, "インストール", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&e.version).size(20.0).strong().color(Color32::WHITE));
                theme::badge(ui, e.kind.label(), if e.kind.is_studio() { theme::INFO } else { theme::ACCENT });
                let date = driver::parse_date(&e.date).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or(e.date.clone());
                ui.label(RichText::new(format!("公開 {date}  {}", e.size)).color(theme::MUTED));
                if let Some(pdf) = &e.pdf {
                    if ui.link("リリースノート (PDF)").clicked() {
                        crate::sys::open_url(pdf);
                    }
                }
            });
            egui::ScrollArea::vertical().id_salt("notes").max_height(100.0).show(ui, |ui| {
                ui.label(if e.notes.is_empty() { "(リリースノートの要約はありません)" } else { &e.notes });
            });
            ui.add_space(8.0);

            ui.label(RichText::new("インストール方法").strong());
            ui.columns(2, |cols| {
                for (col, clean) in cols.iter_mut().zip([false, true]) {
                    let on = self.clean == clean;
                    let fill = if on { theme::CARD_HI } else { Color32::from_rgb(42, 46, 51) };
                    let stroke = if on { theme::ACCENT } else { Color32::from_rgb(60, 66, 72) };
                    let r = theme::card_frame(fill).stroke(egui::Stroke::new(if on { 2.0 } else { 1.0 }, stroke)).show(col, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(if on { "● " } else { "○ " }).color(stroke).size(15.0));
                        if clean {
                            ui.label(RichText::new("クリーンインストール").strong().size(15.5));
                            ui.label("今のドライバ設定を消してから入れ直します。表示の不具合が続くときや、ダウングレード時に向いています。");
                            ui.label(RichText::new("3D 設定はこのアプリが事前にバックアップし、次回起動時に戻せます。旧コントロールパネルは削除されます(NVIDIA の仕様)。").small().color(theme::MUTED));
                        } else {
                            ui.label(RichText::new("通常(上書き)インストール").strong().size(15.5));
                            ui.label("今の設定を残したまま更新します。普段の更新はこちらで十分です。");
                            ui.label(RichText::new("3D 設定はそのまま引き継がれます。").small().color(theme::MUTED));
                        }
                    });
                    if r.response.interact(egui::Sense::click()).clicked() {
                        self.clean = clean;
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.restore_point, "復元ポイントを作る");
                let has7z = self.seven_zip.is_some();
                ui.add_enabled_ui(has7z, |ui| {
                    ui.checkbox(&mut self.light, "軽量インストール(実験的)")
                        .on_hover_text("NVIDIA App などを入れず、ドライバ本体と選んだ部品だけを入れます。7-Zip が必要です。");
                });
                if !has7z {
                    ui.label(RichText::new("(軽量インストールには 7-Zip が必要)").color(theme::MUTED));
                }
            });
            if self.light {
                ui.horizontal(|ui| {
                    ui.label("    一緒に入れる部品:");
                    ui.checkbox(&mut self.keep_hdaudio, "HD オーディオ(HDMI/DP の音声)");
                    ui.checkbox(&mut self.keep_physx, "PhysX");
                });
            }
            ui.add_space(6.0);
            if !admin {
                ui.horizontal(|ui| {
                    ui.colored_label(theme::WARN, "インストールには管理者権限が必要です。");
                    if ui.button("管理者として再起動").clicked() {
                        *req = Request::RelaunchAdmin;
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
                let method = if self.clean { "クリーン" } else { "通常" };
                if !self.confirm {
                    let verb = if driver::version_key(&e.version) < cur_key { "ダウングレード" } else { "インストール" };
                    if ui.add_enabled(!running && admin, theme::primary_button(format!("{} を{method}で{verb}…", e.version))).clicked() {
                        self.confirm = true;
                    }
                } else {
                    ui.colored_label(theme::WARN, "画面が数回暗転します。ゲームなどを閉じてから進めてください。");
                    if ui.add_enabled(!running, theme::primary_button("実行する")).clicked() {
                        self.confirm = false;
                        *req = Request::BackupThenInstall { entry: e.clone(), opts: opts(false, self) };
                    }
                    if ui.button("やめる").clicked() {
                        self.confirm = false;
                    }
                }
                if ui.add_enabled(!running, egui::Button::new("ダウンロードのみ")).clicked() {
                    *req = Request::BackupThenInstall { entry: e.clone(), opts: opts(true, self) };
                }
                if running && ui.button("キャンセル").clicked() {
                    self.progress.cancel.store(true, Ordering::Relaxed);
                }
            });
        });
        let _ = resp;
        if self.scroll_to_install {
            self.scroll_to_install = false;
            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
        }
    }

    fn wu_card(&mut self, ui: &mut egui::Ui, admin: bool) {
        theme::card(ui, "Windows Update", |ui| {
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
            ui.label(RichText::new("ダウングレードした版が勝手に戻されるのを防ぎます(管理者権限が必要)。").small().color(theme::MUTED));
        });
    }

    fn job_ui(&self, ui: &mut egui::Ui) {
        let job = self.job.lock().unwrap();
        if job.log.is_empty() && !job.running {
            return;
        }
        theme::card(ui, "進行状況", |ui| {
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
