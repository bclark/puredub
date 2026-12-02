#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use puredub_core as audio;
mod capture;
mod history;
mod metadata;
mod output;
mod review;
mod workflow;
use workflow::Step;

use audio::{Audio, Project, Track, parse_time, time};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const CYAN: Color32 = Color32::from_rgb(0, 102, 108);
const AMBER: Color32 = Color32::from_rgb(139, 78, 0);
const WAVE_CYAN: Color32 = Color32::from_rgb(97, 217, 221);
const WAVE_AMBER: Color32 = Color32::from_rgb(243, 182, 108);
enum Event {
    Audio(Box<Result<(Project, Audio, bool), String>>),
    Search(Result<Vec<metadata::Release>, String>),
    Release(
        metadata::Release,
        Result<(String, Vec<metadata::Medium>), String>,
    ),
    Export(Result<output::Report, String>),
    Detail(u64, Result<Vec<f32>, String>),
}

struct PureDub {
    project: Project,
    saved_project: Project,
    audio: Option<Arc<Audio>>,
    releases: Vec<metadata::Release>,
    media: Vec<metadata::Medium>,
    lookup_format: metadata::Format,
    lookup_complete: bool,
    step: Step,
    existing_audio: bool,
    importing_recording: bool,
    source_medium: String,
    output_format: output::Format,
    mp3_bitrate: u16,
    output_parent: Option<PathBuf>,
    last_export: Option<output::Report>,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    busy: bool,
    status: String,
    error: bool,
    request_after: Instant,
    selected: usize,
    cursor: f64,
    quiet_snap: bool,
    output: Option<(rodio::OutputStream, rodio::OutputStreamHandle)>,
    sink: Option<rodio::Sink>,
    playback_start: f64,
    started: Option<Instant>,
    icon: Option<egui::TextureHandle>,
    capture: capture::Setup,
    show_capture: bool,
    history: history::History,
    all_tracks: bool,
    reveal_selected: bool,
    detail_center: f64,
    detail_span: f64,
    detail_range: Option<(usize, usize)>,
    detail_generation: u64,
    detail_peaks: Option<Vec<f32>>,
    detail_loading: bool,
    cursor_text: String,
    loop_cut: bool,
}

impl PureDub {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = Color32::from_rgb(242, 241, 237);
        style.visuals.window_fill = Color32::from_rgb(255, 255, 253);
        style.visuals.extreme_bg_color = Color32::WHITE;
        style.visuals.faint_bg_color = Color32::from_rgb(231, 233, 230);
        style.visuals.override_text_color = Some(Color32::from_rgb(30, 42, 46));
        style.visuals.selection.bg_fill = Color32::from_rgb(201, 231, 229);
        style.visuals.selection.stroke = egui::Stroke::new(1.5_f32, CYAN);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(255, 255, 253);
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(255, 255, 253);
        style.visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, Color32::from_rgb(153, 164, 163));
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(224, 239, 237);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(224, 239, 237);
        style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, CYAN);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(201, 231, 229);
        style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(201, 231, 229);
        style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, CYAN);
        style.visuals.widgets.noninteractive.bg_stroke =
            egui::Stroke::new(1.0_f32, Color32::from_rgb(182, 190, 186));
        style.spacing.item_spacing = Vec2::new(10.0, 9.0);
        style.spacing.button_padding = Vec2::new(13.0, 8.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(16.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(14.0));
        cc.egui_ctx.set_style(style);
        let (tx, rx) = mpsc::channel();
        let icon = load_icon().map(|i| cc.egui_ctx.load_texture("PureDub", i, Default::default()));
        let mut app = Self {
            project: Project::default(),
            saved_project: Project::default(),
            audio: None,
            releases: vec![],
            media: vec![],
            lookup_format: metadata::Format::Cassette,
            lookup_complete: false,
            step: Step::Identify,
            existing_audio: false, importing_recording: false,
            source_medium: "Cassette".into(),
            output_format: output::Format::Flac,
            mp3_bitrate: 320,
            output_parent: None,
            last_export: None,
            tx,
            rx,
            busy: false,
            status: "Identify your album, then continue through the steps. Your original stays untouched.".into(),
            error: false,
            request_after: Instant::now(),
            selected: 0,
            cursor: 0.0,
            quiet_snap: true,
            output: None,
            sink: None,
            playback_start: 0.0,
            started: None,
            icon,
            capture: capture::Setup::default(),
            show_capture: false,
            history: history::History::default(),
            all_tracks: false,
            reveal_selected: true,
            detail_center: 0.0,
            detail_span: 8.0,
            detail_range: None,
            detail_generation: 0,
            detail_peaks: None,
            detail_loading: false,
            cursor_text: time(0.0),
            loop_cut: false,
        };
        if let Some(path) = std::env::args_os().nth(1) {
            let path = PathBuf::from(path);
            if path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("wav"))
            {
                app.import(path, None);
            } else {
                match std::fs::read(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| Project::from_json(&bytes))
                {
                    Ok(project) => {
                        let source = project.source.clone();
                        app.import(source.into(), Some(project));
                    }
                    Err(e) => app.message(Err(e)),
                }
            }
        }
        app
    }
    fn message(&mut self, result: Result<String, String>) {
        self.error = result.is_err();
        self.status = match result {
            Ok(s) | Err(s) => s,
        };
    }
    fn stop(&mut self) {
        self.loop_cut = false;
        if let Some(s) = self.sink.take() {
            s.stop();
        }
        self.started = None;
    }
    fn has_unsaved_changes(&self) -> bool {
        self.project.to_json() != self.saved_project.to_json()
    }

    fn save_project(&mut self) -> bool {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!(
                "side-{}.puredub.json",
                self.project.side.to_lowercase()
            ))
            .add_filter("PureDub JSON", &["json"])
            .save_file()
        else {
            return false;
        };
        let result = self.project.to_json().and_then(|bytes| {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(|e| {
                    format!("Choose a new project filename (existing files are protected): {e}")
                })?;
            file.write_all(&bytes).map_err(|e| e.to_string())
        });
        let saved = result.is_ok();
        if saved {
            self.saved_project = self.project.clone();
        }
        self.message(result.map(|_| {
            "Project saved. It references the original recording; keep that WAV in place.".into()
        }));
        saved
    }

    fn confirm_leave(&mut self) -> bool {
        if !self.has_unsaved_changes() {
            return true;
        }
        match rfd::MessageDialog::new()
            .set_title("Unsaved PureDub changes")
            .set_description("Save your project before continuing?\nYes: save to a new project file.\nNo: discard unsaved changes.\nCancel: keep working.")
            .set_level(rfd::MessageLevel::Warning)
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show()
        {
            rfd::MessageDialogResult::Yes => self.save_project(),
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    fn import(&mut self, path: PathBuf, project: Option<Project>) {
        self.importing_recording = false;
        self.stop();
        self.busy = true;
        self.status = "Loading WAV… Building the waveform.".into();
        self.error = false;
        let tx = self.tx.clone();
        let opened_project = project.is_some();
        let project = project.unwrap_or_else(|| self.project.clone());
        std::thread::spawn(move || {
            let result = load_side(&path, project, opened_project);
            let _ = tx.send(Event::Audio(Box::new(result)));
        });
    }
    fn events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Audio(r) => {
                    self.busy = false;
                    match *r {
                        Ok((project, a, opened_project)) => {
                            self.project = project;
                            if opened_project {
                                self.saved_project = self.project.clone();
                                self.releases.clear();
                                self.media.clear();
                                self.lookup_complete = false;
                            }
                            self.history.reset(&self.project);
                            self.detail_range = None;
                            self.detail_peaks = None;
                            self.detail_loading = false;
                            self.detail_generation += 1;
                            self.select_track(review::first_track(&self.project));
                            self.message(Ok(format!("Imported {} · {} Hz · {}-bit · {} channels · {} full-scale samples",time(a.duration()),a.spec().sample_rate,a.spec().bits_per_sample,a.spec().channels,a.full_scale_samples())));
                            self.audio = Some(Arc::new(a));
                            let captured = std::mem::take(&mut self.importing_recording);
                            self.existing_audio = !captured;
                            self.step = if captured || opened_project {
                                Step::Review
                            } else {
                                Step::Identify
                            };
                        }
                        Err(e) => {
                            self.importing_recording = false;
                            self.message(Err(format!("Could not open the recording. Check its path and PCM WAV format, then try again.\n{e}")));
                        }
                    }
                }
                Event::Search(r) => {
                    self.busy = false;
                    match r {
                        Ok(rs) => {
                            self.lookup_complete = true;
                            self.status = if rs.is_empty() {
                                if self.lookup_format != metadata::Format::Cd {format!("No {} editions found. Try a CD track list, or enter tracks manually.",self.lookup_format.name())}
                                else {"No CD editions found. Check the names, or add tracks in Advanced.".into()}
                            } else {format!("{} {} editions found. Choose one to load its tracks.",rs.len(),self.lookup_format.name())};
                            self.releases = rs;
                        }
                        Err(e) => self.message(Err(format!("MusicBrainz search unavailable. Try again shortly, or enter tracks manually.\n{e}"))),
                    }
                }
                Event::Release(release, r) => {
                    self.busy = false;
                    match r {
                        Ok((date, media)) => {
                            self.project.release_id = release.id;
                            self.project.album = release.title;
                            if !release.artist.is_empty() {self.project.artist=release.artist;}
                            if self.lookup_format != metadata::Format::Cd || self.project.year.is_empty() {
                                self.project.year = date;
                            }
                            self.media = media;
                            self.message(Ok(if self.media.is_empty() {
                                "This release has no matching media. Choose another edition.".into()
                            } else {"Choose the medium below to use its track list.".into()}));
                        }
                        Err(e) => self.message(Err(format!("Could not load this edition. Try another result, or add tracks in Advanced.\n{e}"))),
                    }
                }
                Event::Export(r) => {
                    self.busy = false;
                    match r {
                        Ok(report) => {
                            self.message(Ok(format!(
                                "Saved and validated {} {} tracks in {}. Project copy included.",
                                report.count,
                                report.format.name(),
                                report.folder.display()
                            )));
                            self.last_export = Some(report);
                        }
                        Err(e) => self.message(Err(format!(
                            "Export failed. Check the details and retry in a new folder.\n{e}"
                        ))),
                    }
                }
                Event::Detail(generation, result) => {
                    if generation == self.detail_generation {
                        self.detail_loading = false;
                        match result {
                            Ok(peaks) => self.detail_peaks = Some(peaks),
                            Err(e) => {
                                self.detail_peaks = Some(Vec::new());
                                self.message(Err(e));
                            }
                        }
                    }
                }
            }
        }
    }
    fn play(&mut self, start: f64, seconds: f64) -> Result<(), String> {
        self.stop();
        let a = self.audio.as_ref().ok_or("Import audio first.")?;
        if self.output.is_none() {
            self.output = Some(
                rodio::OutputStream::try_default()
                    .map_err(|e| format!("Cannot open playback device: {e}"))?,
            );
        }
        let sink =
            rodio::Sink::try_new(&self.output.as_ref().unwrap().1).map_err(|e| e.to_string())?;
        let ch = a.spec().channels as usize;
        let first = a.frame(start) * ch;
        let last = a.frame((start + seconds).min(a.duration())) * ch;
        let scale = (1u32 << (a.spec().bits_per_sample - 1)) as f32;
        let mut samples = Vec::with_capacity(last - first);
        for frame in (first / ch..last / ch).step_by(audio::MAX_READ_FRAMES) {
            let count = (last / ch - frame).min(audio::MAX_READ_FRAMES);
            samples.extend(
                a.read_frames(frame, count)?
                    .into_iter()
                    .map(|s| s as f32 / scale),
            );
        }
        sink.append(rodio::buffer::SamplesBuffer::new(
            a.spec().channels,
            a.spec().sample_rate,
            samples,
        ));
        self.sink = Some(sink);
        self.cursor = start;
        self.playback_start = start;
        self.started = Some(Instant::now());
        Ok(())
    }
    fn suggest(&mut self) -> Result<String, String> {
        let a = self.audio.as_ref().ok_or("Import a WAV recording first.")?;
        self.project.suggest_starts(a, self.quiet_snap)?;
        Ok("Suggested starts are ready. Listen across each cut before exporting; the last track ends at Side end.".into())
    }
    fn files(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Project", |ui| self.project_files(ui));
        if ui
            .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
            .on_hover_text("Undo the last project edit (Ctrl+Z outside a text field).")
            .clicked()
        {
            self.history.undo(&mut self.project);
            self.ensure_selection();
            self.select_track(self.selected);
        }
        if ui
            .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
            .on_hover_text("Redo the last project edit (Ctrl+Shift+Z outside a text field).")
            .clicked()
        {
            self.history.redo(&mut self.project);
            self.ensure_selection();
            self.select_track(self.selected);
        }
    }
    fn project_files(&mut self, ui: &mut egui::Ui) {
        if ui.button("Import side WAV…").clicked()
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("PCM WAV", &["wav"])
                .pick_file()
            && self.confirm_leave()
        {
            ui.close();
            self.import(p, None);
        }
        if ui.button("Open project…").clicked()
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("PureDub JSON", &["json"])
                .pick_file()
        {
            ui.close();
            let r = (|| {
                let p = Project::from_json(&std::fs::read(p).map_err(|e| e.to_string())?)?;
                Ok(p)
            })();
            match r {
                Ok(p) => {
                    let source = p.source.clone();
                    if self.confirm_leave() {
                        self.import(source.into(), Some(p));
                    }
                }
                Err(e) => self.message(Err(e)),
            }
        }
        if ui.button("Save project copy…").clicked() {
            ui.close();
            self.save_project();
        }
    }
    fn release_panel(&mut self, ui: &mut egui::Ui) {
        ui.label("Search with a few words from the album title. Artist is optional.");
        ui.add_space(6.0);
        let label = ui.label("Album");
        ui.add(
            egui::TextEdit::singleline(&mut self.project.album)
                .hint_text("Full title or a few words, e.g. Bizarre Ride")
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
        let label = ui.label("Artist (optional)");
        ui.add(
            egui::TextEdit::singleline(&mut self.project.artist)
                .hint_text("Narrow the results by artist")
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
        let can_search = !self.busy
            && Instant::now() >= self.request_after
            && (!self.project.artist.trim().is_empty() || !self.project.album.trim().is_empty());
        let mut search = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    can_search,
                    egui::Button::new(if self.source_medium == "Vinyl" {
                        "Search vinyl"
                    } else {
                        "Search cassettes"
                    }),
                )
                .clicked()
            {
                search = Some(if self.source_medium == "Vinyl" {
                    metadata::Format::Vinyl
                } else {
                    metadata::Format::Cassette
                });
            }
            if ui
                .add_enabled(can_search, egui::Button::new("Try CD track list"))
                .clicked()
            {
                search = Some(metadata::Format::Cd);
            }
        });
        if let Some(format) = search {
            self.busy = true;
            self.error = false;
            self.lookup_format = format;
            self.lookup_complete = false;
            self.releases.clear();
            self.media.clear();
            self.status = format!("Searching {} editions…", format.name());
            self.request_after = Instant::now() + Duration::from_millis(1100);
            let tx = self.tx.clone();
            let artist = self.project.artist.clone();
            let album = self.project.album.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Event::Search(metadata::search(&artist, &album, format)));
            });
        }
        ui.small("Only your search terms are sent to MusicBrainz. Audio stays on this PC.");
        ui.horizontal(|ui| {
            let label = ui.label("Year");
            ui.add(egui::TextEdit::singleline(&mut self.project.year).desired_width(100.0))
                .labelled_by(label.id);
        });
        if !self.releases.is_empty() || self.lookup_complete {
            ui.separator();
        }
        if self.lookup_complete {
            if self.releases.is_empty() {
                ui.label(if self.lookup_format != metadata::Format::Cd {
                    "No matching editions found. Try CD track list above, or enter tracks in the track list."
                } else {
                    "No CD editions found. Check the names or add tracks in the track list."
                });
            } else {
                ui.label(RichText::new(format!("{} editions", self.lookup_format.name())).strong());
            }
        }
        if self.lookup_format == metadata::Format::Cd {
            ui.colored_label(AMBER,"CD reference only: tracks and lengths may differ. Confirm the order and assign Side A/B in the track list.");
        }
        let mut chosen = None;
        for (i, m) in self.media.iter().enumerate() {
            if ui
                .button(format!("Use {} ({} tracks)", m.label, m.tracks.len()))
                .clicked()
            {
                chosen = Some(i);
            }
        }
        if let Some(i) = chosen {
            if !self.project.tracks.is_empty() && rfd::MessageDialog::new()
                .set_title("Replace the album track list?")
                .set_description("Replace all titles, side assignments and start times with this edition's tracks? The original WAV stays unchanged. Undo restores your previous track list.")
                .set_buttons(rfd::MessageButtons::OkCancel).show()!=rfd::MessageDialogResult::Ok {return;}
            self.project.tracks = self.media[i].tracks.clone();
            if self.lookup_format == metadata::Format::Cd {
                self.all_tracks = true;
            }
            self.select_track(review::first_track(&self.project));
            let message = if self.lookup_format == metadata::Format::Cd {
                "CD reference loaded. Confirm track order and assign ? tracks to A/B in Track list & sides before continuing. Durations may differ from your recording."
            } else if self.media[i].inferred_sides {
                "Some side labels are missing. Assign ? tracks to A/B from the sleeve before suggesting cuts."
            } else {
                "Track list loaded. Confirm it against the sleeve, then suggest cuts."
            };
            self.message(Ok(message.into()));
        }
        let mut load = None;
        let mut results = |ui: &mut egui::Ui| {
            for release in &self.releases {
                ui.add_space(6.0);
                if ui
                    .add_enabled(
                        !self.busy && Instant::now() >= self.request_after,
                        egui::Button::new(&release.title)
                            .min_size(egui::vec2(ui.available_width(), 28.0))
                            .wrap(),
                    )
                    .clicked()
                {
                    load = Some(release.clone());
                }
                ui.small(format!("{} · {}", release.artist, release.detail));
            }
        };
        if self.media.is_empty() {
            results(ui);
        } else {
            egui::CollapsingHeader::new("Change edition")
                .id_salt(("change_edition", &self.project.release_id))
                .show(ui, results);
        }
        if let Some(release) = load {
            self.busy = true;
            self.error = false;
            self.media.clear();
            self.status = format!("Fetching {} track list…", self.lookup_format.name());
            self.request_after = Instant::now() + Duration::from_millis(1100);
            let tx = self.tx.clone();
            let format = self.lookup_format;
            std::thread::spawn(move || {
                let result = metadata::load(&release.id, format);
                let _ = tx.send(Event::Release(release, result));
            });
        }
        if !self.project.release_id.is_empty() {
            ui.hyperlink_to(
                "View release on MusicBrainz",
                format!(
                    "https://musicbrainz.org/release/{}",
                    self.project.release_id
                ),
            );
        }
    }
    fn select_track(&mut self, index: usize) {
        self.stop();
        self.selected = index.min(self.project.tracks.len().saturating_sub(1));
        self.cursor = self
            .project
            .tracks
            .get(self.selected)
            .and_then(|t| parse_time(&t.start).ok())
            .unwrap_or(0.0);
        self.cursor_text = time(self.cursor);
        self.detail_center = self.cursor;
        self.reveal_selected = true;
    }
    fn ensure_selection(&mut self) {
        if !self
            .project
            .tracks
            .get(self.selected)
            .is_some_and(|t| t.side == self.project.side)
        {
            self.select_track(review::first_track(&self.project));
        }
    }
    fn adjust_cut(&mut self, delta: f64) {
        let Some(audio) = &self.audio else {
            return;
        };
        let Some(track) = self.project.tracks.get(self.selected) else {
            return;
        };
        let Ok(start) = parse_time(&track.start) else {
            return;
        };
        let next = (start + delta).max(0.0);
        if review::valid_cut(&self.project, self.selected, next, audio.duration()) {
            self.project.tracks[self.selected].start = time(next);
            self.select_track(self.selected);
        } else {
            self.message(Err(
                "Keep this start inside the recording and between its neighboring track starts."
                    .into(),
            ));
        }
    }
    fn audition_cut(&mut self) {
        let start = self
            .project
            .tracks
            .get(self.selected)
            .and_then(|t| parse_time(&t.start).ok());
        if let Some(start) = start {
            let Some(audio) = &self.audio else {
                return;
            };
            if start >= audio.duration() {
                self.message(Err(
                    "Enter a track start inside this recording before auditioning.".into(),
                ));
                return;
            }
            let first = (start - 3.0).max(0.0);
            let last = (start + 3.0).min(audio.duration());
            let repeat = self.loop_cut;
            match self.play(first, last - first) {
                Ok(()) => self.loop_cut = repeat,
                Err(e) => self.message(Err(e)),
            }
        }
    }
    fn request_detail(&mut self) {
        let Some(a) = &self.audio else {
            return;
        };
        let (start, end) = review::window(self.detail_center, self.detail_span, a.duration());
        let range = (a.frame(start), a.frame(end));
        if self.detail_range == Some(range) || self.detail_loading {
            return;
        }
        self.detail_range = Some(range);
        self.detail_generation += 1;
        self.detail_peaks = None;
        self.detail_loading = true;
        let generation = self.detail_generation;
        let audio = a.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Detail(
                generation,
                review::peaks(&audio, range.0, range.1),
            ));
        });
    }
    fn waveform(&mut self, ui: &mut egui::Ui, detail: bool) {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), if detail { 90.0 } else { 48.0 }),
            egui::Sense::click(),
        );
        response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Other,ui.is_enabled(),if detail {"Cut detail waveform. Use the cursor field or Alt and arrow keys to seek."} else {"Recording overview waveform. Click to seek; use the cursor field for keyboard navigation."}));
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4.0, Color32::from_rgb(10, 18, 25));
        let Some(audio) = &self.audio else {
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Import a WAV or set recording levels to begin",
                egui::FontId::proportional(16.0),
                WAVE_CYAN,
            );
            return;
        };
        let (start, end) = if detail {
            review::window(self.detail_center, self.detail_span, audio.duration())
        } else {
            (0.0, audio.duration())
        };
        let span = (end - start).max(0.0001);
        let x = |s: f64| rect.left() + ((s - start) / span) as f32 * rect.width();
        let bottom = rect.bottom() - 20.0;
        let mid = (rect.top() + bottom) / 2.0;
        let peaks = if detail {
            self.detail_peaks.as_deref().unwrap_or(&[])
        } else {
            audio.peaks()
        };
        for (i, peak) in peaks.iter().enumerate() {
            let px = rect.left() + i as f32 / peaks.len() as f32 * rect.width();
            let h = peak * (bottom - rect.top()) * 0.44;
            p.line_segment(
                [egui::pos2(px, mid - h), egui::pos2(px, mid + h)],
                egui::Stroke::new(1.0_f32, WAVE_CYAN),
            );
        }
        if detail && self.detail_peaks.is_none() {
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Reading cut detail…",
                egui::FontId::proportional(14.0),
                WAVE_CYAN,
            );
        }
        for (i, track) in self
            .project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.side == self.project.side)
        {
            if let Ok(s) = parse_time(&track.start)
                && s >= start
                && s <= end
            {
                let color = if i == self.selected {
                    Color32::WHITE
                } else {
                    WAVE_AMBER
                };
                p.line_segment(
                    [egui::pos2(x(s), rect.top()), egui::pos2(x(s), bottom)],
                    egui::Stroke::new(if i == self.selected { 2.0_f32 } else { 1.0_f32 }, color),
                );
                p.text(
                    egui::pos2(x(s) + 4.0, rect.top() + 3.0),
                    egui::Align2::LEFT_TOP,
                    format!("{:02}", i + 1),
                    egui::FontId::monospace(12.0),
                    color,
                );
            }
        }
        if self.cursor >= start && self.cursor <= end {
            p.line_segment(
                [
                    egui::pos2(x(self.cursor), rect.top()),
                    egui::pos2(x(self.cursor), bottom),
                ],
                egui::Stroke::new(1.0_f32, WAVE_AMBER),
            );
        }
        for i in 0..=4 {
            let s = start + span * i as f64 / 4.0;
            let align = if i == 4 {
                egui::Align2::RIGHT_TOP
            } else {
                egui::Align2::LEFT_TOP
            };
            p.text(
                egui::pos2(x(s), bottom + 3.0),
                align,
                time(s),
                egui::FontId::monospace(12.0),
                Color32::from_rgb(230, 238, 242),
            );
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let seconds = (start + (pos.x - rect.left()) as f64 / rect.width() as f64 * span)
                .clamp(0.0, audio.duration());
            self.stop();
            self.cursor = seconds;
            self.cursor_text = time(seconds);
            if !detail {
                self.detail_center = seconds;
            }
        }
    }
    fn workbench(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.spacing_mut().button_padding = Vec2::new(12.0, 7.0);
        ui.horizontal_wrapped(|ui| {
            ui.heading("Review");
            let changed = ui
                .selectable_value(&mut self.project.side, "A".into(), "Side A")
                .changed()
                | ui.selectable_value(&mut self.project.side, "B".into(), "Side B")
                    .changed();
            if changed {
                self.select_track(review::first_track(&self.project));
            }
        });
        if ui.button("Edit album details").clicked() {
            self.go_to(Step::Identify);
        }
        if self.audio.is_none() {
            ui.add_space(16.0);
            ui.heading("No recording open");
            ui.label("Use the Project menu to import a side WAV or open a project. Choose Record to capture a tape.");
        } else {
            let name = std::path::Path::new(&self.project.source)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            ui.label(format!("Recording: {name}"))
                .on_hover_text(&self.project.source);
            ui.small("Changing sides filters tracks; it keeps this WAV open.");
            self.ensure_selection();
            let active: Vec<usize> = self
                .project
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.side == self.project.side)
                .map(|(i, _)| i)
                .collect();
            if active.is_empty() {
                if self.project.tracks.iter().any(|t| t.side == "?") {
                    ui.label("Tracks need side assignments. Open Advanced (Alt+A) > Edit track details, enable All album tracks, and assign ? tracks to A/B from the sleeve.");
                } else {
                    ui.label("No tracks on this side. Choose Identify (Alt+M) to find an edition, or add tracks in Advanced (Alt+A).");
                }
            } else {
                let stacked = ui.available_width() < 1000.0;
                let left_width = if stacked {
                    ui.available_width()
                } else {
                    (ui.available_width() * 0.26).clamp(210.0, 300.0)
                };
                let right_width = if stacked {
                    ui.available_width()
                } else {
                    (ui.available_width() - left_width - 26.0).max(200.0)
                };
                let review_height = (ui.clip_rect().height() - 200.0).clamp(260.0, 500.0);
                let list_height = if stacked { 170.0 } else { review_height };
                ui.with_layout(if stacked {egui::Layout::top_down(egui::Align::Min)}else{egui::Layout::left_to_right(egui::Align::Min)},|ui| {
                    ui.allocate_ui_with_layout(Vec2::new(left_width,list_height),egui::Layout::top_down(egui::Align::Min),|ui| {
                        ui.label(RichText::new(format!("Side {} · {} tracks",self.project.side,active.len())).strong());
                        let reveal=std::mem::take(&mut self.reveal_selected);
                        egui::ScrollArea::vertical().id_salt(("review_track_list",&self.project.side)).max_height((list_height-30.0).max(120.0)).show(ui,|ui| {
                            for index in &active {
                                let track=&self.project.tracks[*index];
                                let title=format!("{:02}  {}",index+1,track.title);
                                let response=ui.add_sized([left_width-12.0,32.0],egui::Button::selectable(self.selected==*index,(title,egui::Atom::grow())).truncate()).on_hover_text(format!("{} · starts at {}",track.title,track.start));
                                if reveal && self.selected==*index {response.scroll_to_me(Some(egui::Align::Center));}
                                if response.clicked(){self.select_track(*index);}
                            }
                        });
                    });
                    if !stacked {
                        let (divider,_) = ui.allocate_exact_size(Vec2::new(1.0,review_height),egui::Sense::hover());
                        ui.painter().line_segment([divider.left_top(),divider.left_bottom()],ui.visuals().widgets.noninteractive.bg_stroke);
                    }
                    ui.allocate_ui_with_layout(Vec2::new(right_width,review_height),egui::Layout::top_down(egui::Align::Min),|ui| {
                        let position=active.iter().position(|i|*i==self.selected).unwrap_or(0);
                        if let Some(track)=self.project.tracks.get(self.selected) {
                            ui.heading(format!("{:02} · {}",self.selected+1,track.title));
                            ui.monospace(format!("Starts at {}",if track.start.is_empty(){"not set"}else{&track.start}));
                        }
                        self.request_detail();self.waveform(ui,true);
                        ui.horizontal_wrapped(|ui| {
                            let valid=self.project.tracks.get(self.selected).is_some_and(|t|parse_time(&t.start).is_ok());
                            if ui.add_enabled(valid,egui::Button::new(RichText::new("Listen across cut").color(AMBER))).clicked(){self.audition_cut();}
                            ui.checkbox(&mut self.loop_cut,"Repeat");
                            if ui.button("Stop").clicked(){self.stop();}
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Move start earlier").on_hover_text("Move the start 0.1 seconds earlier. Undo restores it; Advanced offers finer adjustments.").clicked(){self.adjust_cut(-0.1);}
                            if ui.button("Move start later").on_hover_text("Move the start 0.1 seconds later. Undo restores it; Advanced offers finer adjustments.").clicked(){self.adjust_cut(0.1);}
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(position>0,egui::Button::new("Previous track")).clicked(){self.select_track(active[position-1]);}
                            if ui.add_enabled(position+1<active.len(),egui::Button::new("Next track")).clicked(){self.select_track(active[position+1]);}
                        });
                        if self.selected==active[0] {
                            let label=ui.label("First track begins");
                            let response=ui.add(egui::TextEdit::singleline(&mut self.project.tracks[self.selected].start).desired_width(110.0)).labelled_by(label.id);
                            if response.changed(){self.project.offset=self.project.tracks[self.selected].start.clone();if let Ok(s)=parse_time(&self.project.offset){self.detail_center=s;}}
                        }
                        if Some(&self.selected)==active.last() {
                            let label=ui.label("Side ends");
                            ui.add(egui::TextEdit::singleline(&mut self.project.end).desired_width(110.0)).labelled_by(label.id);
                        }
                    });
                });
            }
        }
        ui.add_space(12.0);
        let advanced_key = section_shortcut(ui, egui::Key::A);
        let advanced = egui::CollapsingHeader::new("Advanced · Alt+A")
            .id_salt("review_advanced")
            .show(ui, |ui| {
                ui.add_enabled_ui(self.audio.is_some(), |ui| {
                    egui::CollapsingHeader::new("Recording overview")
                        .show(ui, |ui| self.waveform(ui, false));
                    egui::CollapsingHeader::new("Fine adjustment")
                        .show(ui, |ui| self.fine_adjustment(ui));
                });
                egui::CollapsingHeader::new("Edit track details")
                    .show(ui, |ui| self.track_details(ui));
                self.suggest_controls(ui);
            });
        section_focus(
            &advanced.header_response,
            advanced_key,
            "Alt+A focuses Advanced. Tab between controls; Space opens sections.",
        );
    }

    fn fine_adjustment(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Waveform view").strong());
        ui.horizontal_wrapped(|ui| {
            let selected = self
                .project
                .tracks
                .get(self.selected)
                .and_then(|t| parse_time(&t.start).ok());
            let label = ui.label("Detail span");
            egui::ComboBox::from_id_salt("detail_span")
                .selected_text(format!("{} seconds", self.detail_span))
                .show_ui(ui, |ui| {
                    for span in [2.0, 8.0, 30.0] {
                        ui.selectable_value(&mut self.detail_span, span, format!("{span} seconds"));
                    }
                })
                .response
                .labelled_by(label.id);
            if ui.button("Center on cut").clicked()
                && let Some(start) = selected
            {
                self.detail_center = start;
            }
            if ui.button("Center on cursor").clicked() {
                self.detail_center = self.cursor;
            }
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Cut start").strong());
        ui.horizontal_wrapped(|ui| {
                    for (label,delta) in [("−100 ms",-0.1),("−10 ms",-0.01),("+10 ms",0.01),("+100 ms",0.1)] {
                        if ui.button(label).on_hover_text("Moves the selected track start; Undo restores it. Alt+Shift+Left/Right moves by 10 ms.").clicked() {self.adjust_cut(delta);}
                    }
                    if ui.button("Set cut at cursor").clicked() {
                        let duration=self.audio.as_ref().unwrap().duration();
                        if review::valid_cut(&self.project,self.selected,self.cursor,duration) {
                            self.project.tracks[self.selected].start=time(self.cursor);self.detail_center=self.cursor;
                        } else {self.message(Err("Choose a cursor time between the neighboring track starts.".into()));}
                    }
                });
        ui.add_space(8.0);
        ui.label(RichText::new("Cursor playback").strong());
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Cursor");
            let response = ui
                .add(egui::TextEdit::singleline(&mut self.cursor_text).desired_width(105.0))
                .labelled_by(label.id);
            let go = ui
                .button("Seek")
                .on_hover_text(
                    "Enter m:ss.sss, then Seek. Alt+Left/Right moves the cursor by 10 ms.",
                )
                .clicked()
                || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if go {
                match parse_time(&self.cursor_text) {
                    Ok(s) if s <= self.audio.as_ref().unwrap().duration() => {
                        self.stop();
                        self.cursor = s;
                        self.detail_center = s;
                    }
                    _ => self.message(Err(
                        "Enter a cursor time inside this recording, for example 5:34.690.".into(),
                    )),
                }
            }
            if !go && !response.has_focus() {
                self.cursor_text = time(self.cursor);
            }
            if ui.button("Play 10 seconds").clicked()
                && let Err(e) = self.play(self.cursor, 10.0)
            {
                self.message(Err(e));
            }
            if ui.button("Stop playback").clicked() {
                self.stop();
            }
            ui.label("Alt+arrows: seek · Alt+Shift+arrows: move cut");
        });
    }
    fn suggest_controls(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Suggest track starts").show(ui,|ui| {
            ui.horizontal_wrapped(|ui| {
                let label=ui.label("First track / trim start");
                ui.add(egui::TextEdit::singleline(&mut self.project.offset).desired_width(100.0)).labelled_by(label.id);
                let label=ui.label("Side end");
                ui.add(egui::TextEdit::singleline(&mut self.project.end).desired_width(100.0)).labelled_by(label.id);
                ui.checkbox(&mut self.quiet_snap,"Find nearby quiet (±8s)");
                if ui.add_enabled(self.audio.is_some(),egui::Button::new("Suggest cuts…")).clicked() {
                    let existing=self.project.tracks.iter().any(|t|t.side==self.project.side && !t.start.is_empty());
                    if !existing || rfd::MessageDialog::new().set_title("Replace suggested track starts?")
                        .set_description("Replace all start times on the selected side using reference durations? Titles and the other side stay unchanged. Undo can restore these starts.")
                        .set_buttons(rfd::MessageButtons::OkCancel).show()==rfd::MessageDialogResult::Ok {
                        let result=self.suggest();self.message(result);self.select_track(review::first_track(&self.project));
                    }
                }
            });
        });
    }
    fn track_details(&mut self, ui: &mut egui::Ui) {
        let identifying = self.step == Step::Identify;
        let row_height = 28.0;
        ui.spacing_mut().interact_size.y = row_height;
        ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);
        if identifying {
            ui.label(format!("{} tracks · all sides", self.project.tracks.len()));
        } else {
            ui.checkbox(&mut self.all_tracks, "All album tracks");
        }
        ui.separator();
        ui.small(if identifying {"Assign sides from the sleeve. Track lengths come from the selected release and help suggest cuts; Unknown is okay."}else{"Start is the position in this WAV. Track length comes from the selected release, not a measurement of this recording."});
        let mut remove = None;
        let mut choose = None;
        let compact = ui.available_width() < if identifying { 540.0 } else { 760.0 };
        let title_width = (ui.available_width()
            - if compact {
                140.0
            } else if identifying {
                344.0
            } else {
                457.0
            })
        .max(100.0);
        let scroll_id = ("tracks", self.project.side.clone(), self.all_tracks);
        let reveal = if identifying {
            std::mem::take(&mut self.reveal_selected)
        } else {
            self.reveal_selected
        };
        let mut rows = |ui: &mut egui::Ui| {
            egui::Grid::new(("track_table", compact, identifying))
                .striped(true)
                .min_row_height(row_height)
                .num_columns(if compact {
                    2
                } else if identifying {
                    5
                } else {
                    6
                })
                .spacing([8.0, if identifying { 4.0 } else { 6.0 }])
                .show(ui, |ui| {
                    if !compact {
                        let mut headings=vec![("Track",44.0),("Side",60.0),("Title",title_width),("Track length (s)",128.0)];
                        if !identifying {
                            headings.push(("Start",105.0));
                        }
                        headings.push(("",76.0));
                        for (title,width) in headings {
                            ui.allocate_ui_with_layout(egui::vec2(width,row_height),egui::Layout::left_to_right(egui::Align::Center),|ui| {
                                ui.set_min_size(egui::vec2(width,row_height));
                                ui.label(title);
                            });
                        }
                        ui.end_row();
                    }
                    for (i, t) in self.project.tracks.iter_mut().enumerate() {
                        if !identifying && !self.all_tracks && t.side != self.project.side {
                            continue;
                        }
                        if compact {
                            ui.label("Track");
                        }
                        let selected = ui.add_sized([44.0,row_height],egui::Button::selectable(self.selected == i, format!("{:02}", i + 1)));
                        if selected.clicked() {
                            choose = Some(i);
                        }
                        if reveal && self.selected == i {
                            selected.scroll_to_me(Some(egui::Align::Center));
                        }
                        if compact {
                            ui.end_row();
                            ui.label("Side");
                        }
                        let response = egui::ComboBox::from_id_salt(("side", i))
                            .selected_text(&t.side)
                            .width(60.0)
                            .show_ui(ui, |ui| {
                                for side in ["A", "B", "?"] {
                                    ui.selectable_value(&mut t.side, side.into(), side);
                                }
                            })
                            .response;
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::ComboBox,
                                ui.is_enabled(),
                                format!("Track {:02} side", i + 1),
                            )
                        });
                        if compact {
                            ui.end_row();
                            ui.label("Title");
                        }
                        let response = ui.add_sized(
                            [title_width, row_height],
                            egui::TextEdit::singleline(&mut t.title).id_salt(("title", i)),
                        );
                        name_edit(&response, &t.title, format!("Track {:02} title", i + 1));
                        if compact {
                            ui.end_row();
                            ui.label("Track length (s)");
                        }
                        let mut seconds = t.length_ms.unwrap_or(0) as f64 / 1000.0;
                        let response = ui.add_sized([128.0,row_height],
                            egui::DragValue::new(&mut seconds)
                                .range(0.0..=7200.0)
                                .speed(0.1)
                                .max_decimals(3)
                                .custom_formatter(|v, _| {
                                    if v == 0.0 {
                                        "Unknown".into()
                                    } else {
                                        format!("{v:.3}")
                                    }
                                }),
                        ).on_hover_text("Published track length in seconds, used to suggest cuts. It is not measured from your recording. Zero means Unknown.");
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::DragValue,
                                ui.is_enabled(),
                                format!(
                                    "Track {:02} published length in seconds; zero means unknown",
                                    i + 1
                                ),
                            )
                        });
                        if response.changed() {
                            t.length_ms = if seconds > 0.0 {
                                Some((seconds * 1000.0).round() as u64)
                            } else {
                                None
                            };
                        }
                        if !identifying {
                            if compact {
                                ui.end_row();
                                ui.label("Start");
                            }
                            let response = ui.add_sized(
                                [105.0, row_height],
                                egui::TextEdit::singleline(&mut t.start).id_salt(("start", i)),
                            );
                            name_edit(
                                &response,
                                &t.start,
                                format!(
                                    "Track {:02} start in recording, minutes seconds milliseconds",
                                    i + 1
                                ),
                            );
                            if response.changed()
                                && i == self.selected
                                && let Ok(start) = parse_time(&t.start)
                            {
                                self.detail_center = start;
                            }
                        }
                        if compact {
                            ui.end_row();
                            ui.label("");
                        }
                        if ui
                            .add_sized([76.0,row_height],egui::Button::new("Remove"))
                            .on_hover_text(
                                "Remove this track. Undo restores the row and its timing.",
                            )
                            .clicked()
                        {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
        };
        if identifying {
            rows(ui);
        } else {
            egui::ScrollArea::vertical()
                .id_salt(scroll_id)
                .max_height(180.0)
                .show(ui, rows);
        }
        if let Some(i) = remove {
            self.project.tracks.remove(i);
            if self.selected > i {
                self.selected -= 1;
            }
            self.ensure_selection();
        }
        if let Some(i) = choose {
            if self.project.tracks[i].side != self.project.side {
                self.project.side = self.project.tracks[i].side.clone();
            }
            self.select_track(i);
        }
        ui.horizontal_wrapped(|ui| {
            if identifying {
                ui.label("New track side");
                for side in ["A", "B"] {
                    ui.selectable_value(&mut self.project.side, side.into(), side);
                }
            }
            if ui.button("Add track").clicked() {
                self.project.tracks.push(Track {
                    title: "Untitled".into(),
                    side: self.project.side.clone(),
                    start: time(self.cursor),
                    ..Default::default()
                });
                self.select_track(self.project.tracks.len() - 1);
            }
            ui.small("Undo restores removed tracks and timing edits.");
        });
    }
    fn go_to(&mut self, step: Step) {
        self.stop();
        self.capture.stop_preview();
        self.step = step;
    }
    fn can_visit(&self, step: Step) -> bool {
        if self.busy || self.capture.capturing() {
            return false;
        }
        match step {
            Step::Identify | Step::Output => true,
            Step::Levels => !self.existing_audio,
            Step::Record => {
                !self.existing_audio && self.capture.ready() && self.output_parent.is_some()
            }
            Step::Review | Step::Save => self.audio.is_some(),
        }
    }
    fn can_advance(&self) -> bool {
        self.step.next(self.existing_audio).is_some_and(|next| {
            self.can_visit(next)
                && (self.step != Step::Levels || self.capture.ready())
                && (self.step != Step::Output || self.output_parent.is_some())
                && (self.step != Step::Identify || !self.existing_audio || self.audio.is_some())
        })
    }
    fn identify_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Identify your tape or record");
        ui.horizontal_wrapped(|ui| {
            ui.label("Source");
            for medium in ["Cassette", "Vinyl"] {
                ui.selectable_value(&mut self.source_medium, medium.into(), medium);
            }
            ui.add_space(12.0);
            ui.radio_value(&mut self.existing_audio, false, "Make a new recording");
            ui.radio_value(&mut self.existing_audio, true, "Use an existing WAV")
                .on_hover_text("Skips levels and recording; your original WAV stays unchanged.");
        });
        if self.existing_audio {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Import WAV…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("PCM WAV", &["wav"])
                        .pick_file()
                    && self.confirm_leave()
                {
                    self.import(path, None);
                }
                if !self.project.source.is_empty() {
                    let name = std::path::Path::new(&self.project.source)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    ui.label(format!("Recording: {name}"))
                        .on_hover_text(&self.project.source);
                }
            });
        }
        ui.add_space(12.0);
        let height = ui.available_height().max(180.0);
        if ui.available_width() >= 900.0 {
            let left = (ui.available_width() * 0.34).clamp(300.0, 420.0);
            let right = ui.available_width() - left - ui.spacing().item_spacing.x;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::Frame::group(ui.style())
                            .fill(ui.visuals().window_fill)
                            .show(ui, |ui| {
                                ui.set_width((left - 20.0).max(200.0));
                                ui.heading("Album lookup");
                                egui::ScrollArea::vertical()
                                    .id_salt("identify_lookup")
                                    .auto_shrink([false, false])
                                    .max_height((height - 48.0).max(120.0))
                                    .show(ui, |ui| self.release_panel(ui));
                            });
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(right, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::Frame::group(ui.style())
                            .fill(ui.visuals().window_fill)
                            .show(ui, |ui| {
                                ui.set_width((right - 20.0).max(200.0));
                                ui.heading("Track list & sides");
                                egui::ScrollArea::vertical()
                                    .id_salt("identify_tracks")
                                    .auto_shrink([false, false])
                                    .max_height((height - 48.0).max(120.0))
                                    .show(ui, |ui| self.identify_tracks(ui));
                            });
                    },
                );
            });
        } else {
            egui::ScrollArea::vertical()
                .id_salt("identify_stacked")
                .show(ui, |ui| {
                    ui.heading("Album lookup");
                    self.release_panel(ui);
                    ui.add_space(16.0);
                    ui.separator();
                    ui.heading("Track list & sides");
                    self.identify_tracks(ui);
                });
        }
    }
    fn identify_tracks(&mut self, ui: &mut egui::Ui) {
        if self.project.tracks.is_empty() {
            ui.label("Choose an edition in Album lookup, or add tracks from the sleeve.");
        }
        self.track_details(ui);
    }
    fn output_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Choose your output");
        ui.label("Your original recording stays as an untouched WAV. These choices apply to the finished tracks.");
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.output_format,
                output::Format::Flac,
                "FLAC · lossless archive",
            );
            ui.selectable_value(
                &mut self.output_format,
                output::Format::Mp3,
                "MP3 · smaller listening files",
            );
        });
        match self.output_format {
            output::Format::Flac => {
                ui.label("Every finished FLAC is decoded and compared sample by sample with the recording.");
            }
            output::Format::Mp3 => {
                ui.label("MP3 is lossy. Finished files are decoded to check format and duration; they cannot match the source sample for sample.");
                ui.horizontal_wrapped(|ui| {
                    ui.label("MP3 quality");
                    for bitrate in [192, 256, 320] {
                        ui.selectable_value(
                            &mut self.mp3_bitrate,
                            bitrate,
                            format!("{bitrate} kbps"),
                        );
                    }
                });
                ui.small("32, 44.1 and 48 kHz source WAVs supported. Keep the original WAV or choose FLAC for an archive.");
            }
        }
        ui.add_space(12.0);
        if ui.button("Choose destination…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_title("Choose parent folder for finished tracks")
                .pick_folder()
        {
            self.output_parent = Some(path);
        }
        if let Some(parent) = &self.output_parent {
            ui.label(parent.display().to_string());
            ui.small("A new album/side folder will be created. Existing exports are protected.");
        } else {
            ui.label("Choose a destination before continuing.");
        }
        egui::CollapsingHeader::new("Advanced output details").show(ui,|ui| {
            ui.label("No automatic gain, noise reduction, fades or normalization. Track names, tags and cuts are checked in Review & save.");
            ui.label("Live capture: stereo, 24-bit / 48 kHz. Source rate is retained during export.");
        });
    }
    fn export_controls(&mut self, ui: &mut egui::Ui) {
        ui.heading("Validate & save");
        ui.label(format!("{} — {}", self.project.artist, self.project.album));
        let cuts = self
            .audio
            .as_ref()
            .map(|audio| audio::regions(&self.project, audio));
        let cuts_valid = matches!(&cuts, Some(Ok(_)));
        match &cuts {
            Some(Ok(spans)) => {
                ui.colored_label(
                    CYAN,
                    format!(
                        "Track ranges ready · {} tracks on Side {}",
                        spans.len(),
                        self.project.side
                    ),
                );
            }
            Some(Err(error)) => {
                ui.colored_label(AMBER, format!("Review needed: {error}"));
            }
            None => {
                ui.label("Open a recording before exporting.");
            }
        }
        if ui.button("Return to track review").clicked() {
            self.go_to(Step::Review);
        }
        ui.add_space(12.0);
        ui.label(format!(
            "Output: {}{}",
            self.output_format.name(),
            if self.output_format == output::Format::Mp3 {
                format!(" · {} kbps", self.mp3_bitrate)
            } else {
                String::new()
            }
        ));
        if ui.button("Change output settings").clicked() {
            self.go_to(Step::Output);
        }
        if let Some(parent) = &self.output_parent {
            ui.label(format!("Destination: {}", parent.display()));
        }
        if ui.button("Save project copy…").clicked() {
            self.save_project();
        }
        if let Some(report) = &self.last_export {
            ui.colored_label(
                CYAN,
                format!(
                    "Last completed export: {} {} tracks. {}",
                    report.count,
                    report.format.name(),
                    report.folder.display()
                ),
            );
            ui.small("Later edits need a new export. The last export is left unchanged.");
        }
        egui::Grid::new("export_summary")
            .num_columns(2)
            .spacing([18.0, 6.0])
            .show(ui, |ui| {
                ui.label("Side");
                ui.label(&self.project.side);
                ui.end_row();
                ui.label("Tracks");
                ui.label(
                    self.project
                        .tracks
                        .iter()
                        .filter(|t| t.side == self.project.side)
                        .count()
                        .to_string(),
                );
                ui.end_row();
                if let Some(audio) = &self.audio {
                    ui.label("Source audio");
                    ui.label(format!(
                        "{}-bit · {} Hz · {} channels",
                        audio.spec().bits_per_sample,
                        audio.spec().sample_rate,
                        audio.spec().channels
                    ));
                    ui.end_row();
                }
            });
        if ui
            .add_enabled(
                cuts_valid && self.output_parent.is_some(),
                egui::Button::new(RichText::new("Export, validate & save tracks").color(CYAN)),
            )
            .clicked()
            && let Some(parent) = self.output_parent.clone()
        {
            let a = self.audio.as_ref().unwrap().clone();
            let p = self.project.clone();
            let tx = self.tx.clone();
            self.busy = true;
            self.error = false;
            self.stop();
            let format = self.output_format;
            let bitrate = self.mp3_bitrate;
            self.status = format!(
                "Exporting and validating {} tracks… Keep PureDub open.",
                format.name()
            );
            std::thread::spawn(move || {
                let _ = tx.send(Event::Export(output::export(
                    &p, &a, &parent, format, bitrate,
                )));
            });
        }
        if self.output_parent.is_none() {
            ui.label("Choose a destination in Choose output before exporting.");
        }
    }
}

impl eframe::App for PureDub {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.events();
        self.history.observe(&self.project, None);
        if let Some(path) = self.capture.poll() {
            if self.confirm_leave() {
                self.import(path, None);
                self.importing_recording = true;
            } else {
                self.message(Ok(format!(
                    "Recording saved at {}. Import it when you are ready.",
                    path.display()
                )));
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.capture.capturing() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.message(Err(
                    "Stop the recording or wait for the 10-second sample before closing PureDub."
                        .into(),
                ));
            } else if self.busy {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.message(Err(
                    "Wait for the current operation to finish before closing PureDub.".into(),
                ));
            } else if !self.confirm_leave() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        if let Some(started) = self.started {
            if self.sink.as_ref().is_some_and(|s| !s.empty()) {
                self.cursor = (self.playback_start + started.elapsed().as_secs_f64())
                    .min(self.audio.as_ref().map_or(0.0, |a| a.duration()));
            } else {
                if self.loop_cut {
                    self.audition_cut();
                } else {
                    self.started = None;
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(80));
        if !self.busy
            && !self.capture.capturing()
            && ctx.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::ALT,
                    egui::Key::M,
                ))
            })
        {
            self.go_to(Step::Identify);
        }
        self.show_capture = matches!(self.step, Step::Levels | Step::Record);
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if let Some(icon) = &self.icon {
                    ui.image((icon.id(), Vec2::splat(44.0)));
                }
                ui.label(RichText::new("PureDub").size(30.0).strong());
                if self.has_unsaved_changes() {
                    ui.label(RichText::new("Unsaved changes").color(AMBER));
                }
                ui.add_space(10.0);
                ui.small("Faithful tape capture. Tracks made simple.");
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for step in Step::ALL {
                    let skipped =
                        self.existing_audio && matches!(step, Step::Levels | Step::Record);
                    let label = if skipped {
                        format!("{} · skipped", step.label())
                    } else {
                        step.label().into()
                    };
                    if ui
                        .add_enabled(
                            self.can_visit(step),
                            egui::Button::selectable(self.step == step, label),
                        )
                        .clicked()
                    {
                        self.go_to(step);
                    }
                }
                ui.add_space(12.0);
                ui.add_enabled_ui(!self.busy && !self.capture.capturing(), |ui| self.files(ui));
            });
            ui.add_space(6.0);
        });
        self.show_capture = matches!(self.step, Step::Levels | Step::Record);
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                if self.busy {
                    ui.spinner();
                }
                let status = if self.show_capture && !self.busy && !self.error {
                    "Audio stays on this PC. Keep your physical settings unchanged after accepting levels."
                } else {
                    &self.status
                };
                ui.label(
                    RichText::new(status.lines().next().unwrap_or(status)).color(
                        if self.error {
                            Color32::from_rgb(165, 43, 35)
                        } else {
                            CYAN
                        },
                    ),
                );
            });
            if self.error
                && let Some((_, details)) = self.status.split_once('\n')
            {
                egui::CollapsingHeader::new("Error details").show(ui, |ui| {
                    ui.label(details);
                });
            }
            ui.add_space(5.0);
        });
        egui::TopBottomPanel::bottom("workflow_navigation").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(back) = self.step.back(self.existing_audio)
                    && ui
                        .add_enabled(self.can_visit(back), egui::Button::new("Back"))
                        .clicked()
                {
                    self.go_to(back);
                }
                if let Some(next) = self.step.next(self.existing_audio) {
                    let allowed = self.can_advance();
                    if ui
                        .add_enabled(
                            allowed,
                            egui::Button::new(format!(
                                "Continue to {}",
                                next.label().split_once(". ").unwrap().1
                            )),
                        )
                        .clicked()
                    {
                        self.go_to(next);
                    }
                    if !allowed && !self.busy && !self.capture.capturing() {
                        ui.label(match self.step {
                            Step::Identify => "Import a WAV to continue.",
                            Step::Levels => "Accept your level check to continue.",
                            Step::Output if self.output_parent.is_none() => {
                                "Choose a destination to continue."
                            }
                            _ => "Return to Set levels and accept a fresh check.",
                        });
                    }
                }
            });
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_enabled_ui(!self.busy, |ui| {
                if matches!(self.step, Step::Levels | Step::Record) {
                    self.capture.ui(ui, self.step == Step::Record);
                } else if self.step == Step::Identify {
                    self.identify_screen(ui);
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt(("workflow_scroll", self.step as u8))
                        .show(ui, |ui| match self.step {
                            Step::Output => self.output_screen(ui),
                            Step::Review => self.workbench(ui),
                            Step::Save => self.export_controls(ui),
                            _ => {}
                        });
                }
            });
        });
        if !self.busy && !self.capture.capturing() && !self.show_capture {
            // Text editors keep their native editing shortcuts; project-level
            // Undo/Redo is always available through the named toolbar buttons.
            if !ctx.output(|o| o.ime.is_some()) {
                let undo = ctx.input_mut(|i| {
                    i.consume_shortcut(&egui::KeyboardShortcut::new(
                        egui::Modifiers::COMMAND,
                        egui::Key::Z,
                    ))
                });
                let redo = ctx.input_mut(|i| {
                    i.consume_shortcut(&egui::KeyboardShortcut::new(
                        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                        egui::Key::Z,
                    ))
                });
                if undo {
                    self.history.undo(&mut self.project);
                    self.ensure_selection();
                    self.select_track(self.selected);
                }
                if redo {
                    self.history.redo(&mut self.project);
                    self.ensure_selection();
                    self.select_track(self.selected);
                }
            }
            for (key, delta) in [(egui::Key::ArrowLeft, -0.01), (egui::Key::ArrowRight, 0.01)] {
                if ctx.input_mut(|i| {
                    i.consume_shortcut(&egui::KeyboardShortcut::new(
                        egui::Modifiers::ALT | egui::Modifiers::SHIFT,
                        key,
                    ))
                }) {
                    self.adjust_cut(delta);
                } else if ctx.input_mut(|i| {
                    i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::ALT, key))
                }) && let Some(audio) = &self.audio
                {
                    let cursor = (self.cursor + delta).clamp(0.0, audio.duration());
                    self.stop();
                    self.cursor = cursor;
                    self.cursor_text = time(cursor);
                    self.detail_center = cursor;
                }
            }
        }
        let text_field = if ctx.output(|o| o.ime.is_some()) {
            ctx.memory(|m| m.focused())
        } else {
            None
        };
        self.history.observe(&self.project, text_field);
    }
}

pub(crate) fn section_shortcut(ui: &mut egui::Ui, key: egui::Key) -> bool {
    ui.is_enabled()
        && ui.input_mut(|i| {
            i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::ALT, key))
        })
}

pub(crate) fn section_focus(response: &egui::Response, requested: bool, hint: &str) {
    response.clone().on_hover_text(hint);
    if requested {
        response.request_focus();
        response.scroll_to_me(Some(egui::Align::Min));
    }
}

fn name_edit(response: &egui::Response, value: &str, label: String) {
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(response.enabled(), value, value, "");
        info.label = Some(label.clone());
        info
    });
}

// Prepare the replacement completely before changing the visible session.
fn load_side(
    path: &std::path::Path,
    mut project: Project,
    opened_project: bool,
) -> Result<(Project, Audio, bool), String> {
    let audio = Audio::load(path)?;
    if !opened_project {
        project.end = time(audio.duration());
        for track in &mut project.tracks {
            if track.side == project.side {
                track.start.clear();
            }
        }
    } else if project.end.is_empty() {
        project.end = time(audio.duration());
    }
    project.source = path.to_string_lossy().into();
    Ok((project, audio, opened_project))
}

fn load_icon() -> Option<egui::ColorImage> {
    let image = image::load_from_memory(include_bytes!("../assets/puredub.png"))
        .ok()?
        .to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        &image,
    ))
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1240.0, 850.0])
        .with_min_inner_size([980.0, 700.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(egui::IconData {
            rgba: icon.pixels.iter().flat_map(|p| p.to_array()).collect(),
            width: icon.size[0] as u32,
            height: icon.size[1] as u32,
        });
    }
    eframe::run_native(
        "PureDub",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(PureDub::new(cc)))),
    )
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[test]
    fn replacement_loads_preserve_edits_on_failure_and_reset_only_imported_side() {
        let root = std::env::temp_dir().join(format!(
            "puredub-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("synthetic.wav");
        let mut writer = hound::WavWriter::create(
            &source,
            hound::WavSpec {
                channels: 1,
                sample_rate: 8000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for _ in 0..8000 {
            writer.write_sample(0i16).unwrap();
        }
        writer.finalize().unwrap();
        let saved = Project {
            source: "original.wav".into(),
            end: "0:00.900".into(),
            tracks: vec![
                Track {
                    side: "A".into(),
                    start: "0:00.100".into(),
                    ..Default::default()
                },
                Track {
                    side: "B".into(),
                    start: "0:00.200".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let mut current = saved.clone();
        current.tracks[0].title = "Edited title".into();
        let before = current.clone();
        std::fs::write(root.join("invalid.wav"), b"invalid WAV").unwrap();
        for path in [root.join("missing.wav"), root.join("invalid.wav")] {
            for opened in [false, true] {
                assert!(load_side(&path, current.clone(), opened).is_err());
                assert_eq!(current.to_json(), before.to_json());
                assert_ne!(current.to_json(), saved.to_json());
            }
        }
        let (imported, audio, opened) = load_side(&source, current.clone(), false).unwrap();
        assert!(!opened);
        assert_eq!(audio.duration(), 1.0);
        assert_eq!(imported.end, "0:01.000");
        assert_eq!(imported.tracks[0].start, "");
        assert_eq!(imported.tracks[1].start, current.tracks[1].start);
        assert_eq!(imported.tracks[1].title, current.tracks[1].title);
        assert_eq!(imported.tracks[0].title, "Edited title");
        current.source = source.to_string_lossy().into();
        let (reopened, _, opened) = load_side(&source, current.clone(), true).unwrap();
        assert!(opened);
        assert_eq!(reopened.to_json(), current.to_json());
        let (tx, rx) = mpsc::channel();
        let mut app = PureDub {
            project: current.clone(),
            saved_project: saved.clone(),
            audio: Some(Arc::new(audio)),
            releases: vec![],
            media: vec![],
            lookup_format: metadata::Format::Cassette,
            lookup_complete: false,
            step: Step::Identify,
            existing_audio: false,
            importing_recording: false,
            source_medium: "Cassette".into(),
            output_format: output::Format::Flac,
            mp3_bitrate: 320,
            output_parent: None,
            last_export: None,
            tx,
            rx,
            busy: true,
            status: String::new(),
            error: false,
            request_after: Instant::now(),
            selected: 1,
            cursor: 0.25,
            quiet_snap: true,
            output: None,
            sink: None,
            playback_start: 0.0,
            started: None,
            icon: None,
            capture: capture::Setup::default(),
            show_capture: false,
            history: history::History::default(),
            all_tracks: false,
            reveal_selected: true,
            detail_center: 0.0,
            detail_span: 8.0,
            detail_range: None,
            detail_generation: 0,
            detail_peaks: None,
            detail_loading: false,
            cursor_text: time(0.0),
            loop_cut: false,
        };
        let original_audio = app.audio.clone().unwrap();
        app.tx
            .send(Event::Audio(Box::new(
                Err("Cannot load replacement".into()),
            )))
            .unwrap();
        app.events();
        assert_eq!(app.project.to_json(), current.to_json());
        assert_eq!(app.saved_project.to_json(), saved.to_json());
        assert!(Arc::ptr_eq(app.audio.as_ref().unwrap(), &original_audio));
        assert_eq!(app.cursor, 0.25);
        assert_eq!(app.selected, 1);
        assert!(app.has_unsaved_changes());
        assert!(app.error);
        assert!(!app.busy);
        app.saved_project = current.clone();
        assert!(!app.has_unsaved_changes());
        app.project.album = "Changed".into();
        assert!(app.has_unsaved_changes());
        app.project.album = current.album.clone();
        assert!(!app.has_unsaved_changes());
        app.tx
            .send(Event::Audio(Box::new(load_side(
                &source,
                current.clone(),
                true,
            ))))
            .unwrap();
        app.events();
        assert!(!app.has_unsaved_changes());
        assert_eq!(app.project.to_json(), current.to_json());
        assert_eq!(app.cursor, 0.1);
        app.tx
            .send(Event::Audio(Box::new(load_side(&source, current, false))))
            .unwrap();
        app.events();
        assert!(app.has_unsaved_changes());
        assert_eq!(app.project.tracks[0].start, "");
        app.lookup_format = metadata::Format::Cd;
        app.project.year = "1992".into();
        app.tx
            .send(Event::Release(
                metadata::Release {
                    id: "cd-reference".into(),
                    title: "Complete album title".into(),
                    artist: "Complete artist name".into(),
                    detail: String::new(),
                },
                Ok(("2017".into(), vec![])),
            ))
            .unwrap();
        app.events();
        assert_eq!(app.project.album, "Complete album title");
        assert_eq!(app.project.artist, "Complete artist name");
        assert_eq!(
            app.project.year, "1992",
            "A CD reference must not replace the cassette year"
        );
        assert!(app.status.contains("no matching media"));
        app.tx.send(Event::Search(Ok(vec![]))).unwrap();
        app.events();
        assert!(app.lookup_complete);
        assert!(app.status.contains("No CD editions"));
        app.lookup_format = metadata::Format::Cassette;
        app.tx.send(Event::Search(Ok(vec![]))).unwrap();
        app.events();
        assert!(app.status.contains("Try a CD track list"));
        app.step = Step::Levels;
        app.existing_audio = false;
        assert!(!app.can_advance(), "Levels cannot be skipped with Continue");
        assert!(!app.can_visit(Step::Record));
        app.step = Step::Identify;
        app.existing_audio = true;
        assert!(app.can_advance());
        app.go_to(Step::Output);
        assert!(!app.can_advance(), "A destination is required");
        app.output_parent = Some(root.clone());
        app.output_format = output::Format::Mp3;
        app.mp3_bitrate = 256;
        assert!(app.can_advance());
        app.go_to(Step::Identify);
        assert_eq!(app.mp3_bitrate, 256);
        assert!(app.output_format == output::Format::Mp3);
        assert_eq!(app.output_parent.as_ref(), Some(&root));
        app.step = Step::Record;
        app.importing_recording = true;
        app.tx
            .send(Event::Audio(Box::new(load_side(
                &source,
                app.project.clone(),
                false,
            ))))
            .unwrap();
        app.events();
        assert_eq!(app.step, Step::Review);
        assert!(!app.existing_audio);
        std::fs::remove_file(&source).unwrap();
        std::fs::remove_file(root.join("invalid.wav")).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
}
