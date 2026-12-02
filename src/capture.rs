use eframe::egui::{self, Color32, RichText, Vec2};
use serde::Deserialize;
use std::{
    io::Write,
    path::PathBuf,
    process::{Child, ChildStdin},
    sync::mpsc::Receiver,
    time::Instant,
};
#[cfg(windows)]
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::mpsc,
};

const TARGET: Color32 = Color32::from_rgb(0, 102, 108);
const CAUTION: Color32 = Color32::from_rgb(139, 78, 0);
const HOT: Color32 = Color32::from_rgb(165, 43, 35);

#[derive(Default, Deserialize)]
#[serde(default)]
struct Update {
    kind: String,
    drivers: Vec<String>,
    channels: Vec<String>,
    message: String,
    current: [i32; 2],
    peaks: [i32; 2],
    clipped: [u64; 2],
    seconds: f64,
    #[serde(rename = "writingSeconds")]
    writing_seconds: f64,
    mode: String,
    path: PathBuf,
}

struct Session {
    child: Option<Child>,
    input: ChildStdin,
    updates: Receiver<Update>,
    root: PathBuf,
}

impl Session {
    fn start() -> Result<Self, String> {
        #[cfg(not(windows))]
        {
            Err("Live capture currently requires Windows and an ASIO input driver. WAV import works on this platform.".into())
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let root = std::env::temp_dir().join(format!(
                "puredub-input-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|e| e.to_string())?
                    .as_nanos()
            ));
            std::fs::create_dir(&root).map_err(|e| e.to_string())?;
            for (name, bytes) in [
                ("host.ps1", include_bytes!("../capture/host.ps1").as_slice()),
                (
                    "Capture.cs",
                    include_bytes!("../capture/Capture.cs").as_slice(),
                ),
                (
                    "NAudio.dll",
                    include_bytes!("../capture/vendor/NAudio.dll").as_slice(),
                ),
                (
                    "NAudio-LICENSE.txt",
                    include_bytes!("../capture/vendor/NAudio-LICENSE.txt").as_slice(),
                ),
            ] {
                std::fs::write(root.join(name), bytes).map_err(|e| e.to_string())?;
            }
            let shell = PathBuf::from(
                std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
            )
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
            let mut child = Command::new(shell)
                .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-File"])
                .arg(root.join("host.ps1"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .creation_flags(0x08000000)
                .spawn()
                .map_err(|e| format!("Cannot start the Windows audio helper: {e}"))?;
            let input = child
                .stdin
                .take()
                .ok_or("Cannot open audio control channel")?;
            let output = child.stdout.take().ok_or("Cannot read audio helper")?;
            let (tx, updates) = mpsc::sync_channel(128);
            std::thread::spawn(move || {
                for line in BufReader::new(output).lines() {
                    match line.and_then(|line| {
                        serde_json::from_str::<Update>(&line).map_err(std::io::Error::other)
                    }) {
                        Ok(update) if update.kind == "levels" => {
                            let _ = tx.try_send(update);
                        }
                        Ok(update) => {
                            if tx.send(update).is_err() {
                                return;
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(Update {
                                kind: "error".into(),
                                message: format!("Audio helper failed: {e}"),
                                ..Default::default()
                            });
                            return;
                        }
                    }
                }
                let _ = tx.send(Update { kind: "error".into(), message: "Audio input disconnected. Reconnect to check levels again. Any partial WAV is retained.".into(), ..Default::default() });
            });
            Ok(Self {
                child: Some(child),
                input,
                updates,
                root,
            })
        }
    }
    fn send(&mut self, value: serde_json::Value) -> Result<(), String> {
        writeln!(self.input, "{value}")
            .and_then(|_| self.input.flush())
            .map_err(|e| format!("Audio input disconnected: {e}"))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.send(serde_json::json!({"kind":"quit"}));
        if let Some(mut child) = self.child.take() {
            // Never block the UI on a driver shutdown. EOF/quit finalizes a WAV.
            std::thread::spawn(move || {
                for _ in 0..100 {
                    if child.try_wait().ok().flatten().is_some() {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}

fn db(value: i32) -> f32 {
    (20.0 * ((value.max(1) as f32) / 8_388_608.0).log10()).max(-90.0)
}

fn elapsed(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn guidance(peaks: [i32; 2], clipped: [u64; 2], seconds: f64) -> (&'static str, Color32) {
    let levels = peaks.map(db);
    if clipped.iter().any(|n| *n > 0) {
        (
            "Clipping occurred since the last reset. Lower the gain if needed, then reset the check and play a loud section again.",
            HOT,
        )
    } else if levels.iter().any(|v| *v > -1.0) {
        (
            "A peak since reset came too close to clipping. Lower the gain, reset the check and try again.",
            HOT,
        )
    } else if levels.iter().any(|v| *v < -50.0) {
        (
            "Waiting for stereo audio. Press Play and check both cables and inputs.",
            CAUTION,
        )
    } else if (levels[0] - levels[1]).abs() > 6.0 {
        (
            "Channels differ by over 6 dB. Check left/right connections and gain settings.",
            CAUTION,
        )
    } else if levels.iter().any(|v| *v > -6.0) {
        (
            "A little hot. Lower the gain to leave room for louder passages.",
            CAUTION,
        )
    } else if levels.iter().any(|v| *v < -18.0) {
        (
            "A little quiet. Raise the player volume or interface gain gradually.",
            CAUTION,
        )
    } else if seconds < 10.0 {
        (
            "Levels look promising. Play a loud section for at least 10 seconds.",
            TARGET,
        )
    } else {
        (
            "Good headroom. Listen to a sample, then lock in when you are happy.",
            TARGET,
        )
    }
}

#[derive(Default)]
pub struct Setup {
    session: Option<Session>,
    drivers: Vec<String>,
    driver: String,
    channels: Vec<String>,
    connected: bool,
    connecting: bool,
    levels: Update,
    last_audio: Option<Instant>,
    locked: bool,
    locked_check: Option<serde_json::Value>,
    mode: String,
    pending: bool,
    sample: Option<PathBuf>,
    take: Option<PathBuf>,
    error: Option<String>,
    note: String,
    output: Option<(rodio::OutputStream, rodio::OutputStreamHandle)>,
    sink: Option<rodio::Sink>,
}

impl Setup {
    pub fn capturing(&self) -> bool {
        self.pending || !self.mode.is_empty()
    }
    fn command(&mut self, command: serde_json::Value) {
        let result = self
            .session
            .as_mut()
            .ok_or("Connect an input first.".to_string())
            .and_then(|s| s.send(command));
        if let Err(error) = result {
            self.fail(error);
        }
    }
    fn fail(&mut self, error: String) {
        self.error = Some(error);
        self.note.clear();
        self.connected = false;
        self.connecting = false;
        self.locked = false;
        self.locked_check = None;
        self.levels = Update::default();
        self.last_audio = None;
        self.pending = false;
        self.mode.clear();
        self.session = None;
    }
    pub fn poll(&mut self) -> Option<PathBuf> {
        let mut saved = None;
        loop {
            let update = self
                .session
                .as_ref()
                .and_then(|s| s.updates.try_recv().ok());
            let Some(update) = update else {
                break;
            };
            match update.kind.as_str() {
                "drivers" => {
                    self.drivers = update.drivers;
                    self.driver = self
                        .drivers
                        .iter()
                        .find(|d| d.as_str() == "Focusrite USB ASIO")
                        .or(self.drivers.first())
                        .cloned()
                        .unwrap_or_default();
                    self.note = if self.drivers.is_empty() { "No ASIO inputs found. Install your audio interface's ASIO driver, then retry." } else { "Choose your interface, then start the level check." }.into();
                    if self.drivers.is_empty() {
                        self.session = None;
                    }
                }
                "connected" => {
                    self.connected = true;
                    self.connecting = false;
                    self.channels = update.channels;
                    self.last_audio = Some(Instant::now());
                    self.note = "Press Play on a loud section and adjust the physical volume and gain controls.".into();
                }
                "levels" => {
                    if update.clipped.iter().any(|v| *v > 0) && self.locked && self.mode.is_empty()
                    {
                        self.locked = false;
                        self.note =
                            "Clipping detected after locking. Lower the gain and check again."
                                .into();
                    }
                    self.levels = update;
                    self.last_audio = Some(Instant::now());
                }
                "writing" => {
                    self.pending = false;
                    self.mode = update.mode;
                }
                "saved" => {
                    self.pending = false;
                    self.mode.clear();
                    if update.mode == "sample" {
                        self.sample = Some(update.path);
                        self.note = "10-second sample ready. Listen before deciding.".into();
                    } else {
                        let path = update.path;
                        if let Some(check) = &self.locked_check {
                            let result = std::fs::OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .open(path.with_extension("levels.json"))
                                .and_then(|mut file| {
                                    file.write_all(&serde_json::to_vec_pretty(check).unwrap())
                                });
                            if let Err(e) = result {
                                self.error = Some(format!(
                                    "WAV saved, but could not save the level check: {e}"
                                ));
                            }
                        }
                        self.note = format!("Recording saved: {}", path.display());
                        self.take = Some(path.clone());
                        saved = Some(path);
                    }
                }
                "error" => self.fail(update.message),
                _ => {}
            }
        }
        if self.connected && self.last_audio.is_some_and(|t| t.elapsed().as_secs() > 4) {
            self.fail("Input stopped responding. Reconnect and check your cables. Any partial WAV is retained.".into());
        }
        if saved.is_some() {
            self.session = None;
            self.connected = false;
            self.locked = false;
        }
        saved
    }
    pub(crate) fn stop_preview(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
    }
    fn preview(&mut self) -> Result<(), String> {
        self.stop_preview();
        let audio =
            puredub_core::Audio::load(self.sample.as_ref().ok_or("Capture a sample first")?)?;
        let frames = audio.frame(audio.duration());
        let mut samples = Vec::with_capacity(frames * 2);
        for first in (0..frames).step_by(65536) {
            samples.extend(
                audio
                    .read_frames(first, (frames - first).min(65536))?
                    .into_iter()
                    .map(|v| v as f32 / 8_388_608.0),
            );
        }
        if self.output.is_none() {
            self.output = Some(
                rodio::OutputStream::try_default()
                    .map_err(|e| format!("Cannot play the sample: {e}"))?,
            );
        }
        let sink =
            rodio::Sink::try_new(&self.output.as_ref().unwrap().1).map_err(|e| e.to_string())?;
        sink.append(rodio::buffer::SamplesBuffer::new(2, 48000, samples));
        self.sink = Some(sink);
        Ok(())
    }
    fn can_lock(&self) -> bool {
        self.connected
            && !self.capturing()
            && self.levels.seconds >= 10.0
            && self
                .levels
                .peaks
                .iter()
                .all(|v| db(*v) > -50.0 && db(*v) <= -1.0)
            && self.levels.clipped == [0, 0]
    }
    fn lock_reason(&self) -> String {
        if !self.connected {
            return "Connect your audio interface to begin.".into();
        }
        if self.capturing() {
            return "Wait for the sample or recording to finish before locking.".into();
        }
        if self.levels.clipped.iter().any(|n| *n > 0) {
            return "Lock unavailable: clipping was detected. Reset the check after adjusting your gain.".into();
        }
        if self.levels.peaks.iter().any(|v| db(*v) > -1.0) {
            return "Lock unavailable: a held peak is above −1 dBFS. Lower the gain and reset the check.".into();
        }
        if self.levels.peaks.iter().any(|v| db(*v) <= -50.0) {
            return "Lock unavailable: both inputs need a signal. Press Play and check the left and right connections.".into();
        }
        if self.levels.seconds < 10.0 {
            return format!(
                "Keep playing: {:.1} more seconds needed for the baseline check.",
                (10.0 - self.levels.seconds).max(0.0)
            );
        }
        "Baseline check complete. Listen to a sample and lock when you are happy; the target range is a recommendation.".into()
    }
    pub fn ready(&self) -> bool {
        self.connected && self.locked && !self.capturing()
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, recording_screen: bool) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading(if recording_screen {"Record side"} else {"Set recording levels"});
            if recording_screen && self.pending {ui.spinner();ui.label("Preparing the recording… Keep the player stopped until the recording message appears.");}
            if recording_screen && !self.ready() && !self.capturing() {ui.colored_label(CAUTION,"Return to Set levels to connect the input and accept a fresh level check.");}
            if !self.connected {
                ui.label("Choose the driver for your connected audio interface—for example, Focusrite USB ASIO for a Scarlett.");
            } else if !self.locked && self.mode!="record" {
                ui.label("Play a loud section of your recording. Adjust the player volume and the gain on your audio interface.");
            }
            ui.add_space(12.0);
            if !recording_screen && self.session.is_none() && ui.button("Find audio inputs").clicked() {
                self.error = None; self.note = "Finding installed ASIO inputs…".into();
                match Session::start() { Ok(s) => self.session = Some(s), Err(e) => self.fail(e) }
            }
            if !recording_screen && self.session.is_some() && !self.connected {
                ui.add_enabled_ui(!self.connecting, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let label=ui.label("Audio interface");
                        egui::ComboBox::from_id_salt("capture_device").selected_text(if self.driver.is_empty() { "Choose input" } else { &self.driver }).show_ui(ui, |ui| {
                            for name in &self.drivers { ui.selectable_value(&mut self.driver, name.clone(), name); }
                        }).response.labelled_by(label.id);
                        if ui.add_enabled(!self.driver.is_empty(), egui::Button::new("Start level check")).clicked() {
                            self.connecting = true; self.note = "Connecting to inputs 1 and 2…".into();
                            self.command(serde_json::json!({"kind":"connect","driver":self.driver}));
                        }
                    });
                });
            }
            if self.connected {
                ui.label(RichText::new(format!("Input: {}",self.driver)).strong());
                ui.add_space(10.0);
                for (ch,label) in ["Left / input 1", "Right / input 2"].iter().enumerate() {
                    let value = db(self.levels.current[ch]);
                    let peak = db(self.levels.peaks[ch]);
                    ui.horizontal_wrapped(|ui| { ui.label(*label); ui.monospace(format!("Live {value:.1} dBFS")); });
                    meter(ui,value,peak);
                }
                ui.small("Target peaks −18 to −6 dBFS    ·    More headroom above −6    ·    Clipping at 0");
                ui.add_space(10.0);
                let (advice,color)=guidance(self.levels.peaks,self.levels.clipped,self.levels.seconds);
                ui.colored_label(color, advice);
                if !recording_screen && self.mode!="record" {
                ui.add_enabled_ui(!self.capturing() && !self.locked, |ui| {
                    if ui.button("Reset peak check after adjusting").clicked() {
                        self.levels = Update::default(); self.command(serde_json::json!({"kind":"reset"}));
                    }
                });
                }
                if !recording_screen && self.mode!="record" {
                ui.separator();
                ui.label(RichText::new("Check the sound").strong());
                ui.horizontal_wrapped(|ui| {
                    if !self.locked && ui.add_enabled(!self.capturing() && !self.locked,egui::Button::new("Capture 10-second sample")).clicked() {
                        self.stop_preview();
                        let path=self.session.as_ref().unwrap().root.join(format!("sample-{}.wav",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
                        self.pending=true; self.sample=None;
                        self.command(serde_json::json!({"kind":"sample","path":path}));
                    }
                    if self.sample.is_some() && ui.add_enabled(self.sample.is_some() && !self.capturing(),egui::Button::new("Listen to sample")).clicked() && let Err(e)=self.preview() { self.error=Some(e); }
                    if self.sink.as_ref().is_some_and(|s| !s.empty()) && ui.add_enabled(self.sink.as_ref().is_some_and(|s| !s.empty()),egui::Button::new("Stop listening")).clicked() { self.stop_preview(); }
                });
                if self.mode == "sample" { ui.label(format!("Recording sample… {:.1} / 10s",self.levels.writing_seconds)); }
                ui.add_space(12.0);
                if !self.locked {
                    let allowed = self.can_lock();
                    ui.label(self.lock_reason());
                    if ui.add_enabled(allowed,egui::Button::new(RichText::new("Lock in these levels").color(TARGET))).on_hover_text("Your choice after a 10-second check with stereo signal and no clipping. The target range is a recommendation.").clicked() {
                        self.locked = true; self.stop_preview();
                        self.locked_check=Some(serde_json::json!({"driver":self.driver,"channels":self.channels,"rate":48000,"bits":24,"peak_dbfs":self.levels.peaks.map(db),"clipped":self.levels.clipped,"checked_seconds":self.levels.seconds,"target_peak_dbfs":[-18,-6]}));
                        self.note = "Levels locked. Stop and rewind the tape or cue the record. Leave the physical knobs where they are.".into();
                    }
                } else {
                    ui.colored_label(TARGET,"Levels locked · keep your player and interface settings unchanged");
                    ui.label("Continue to Choose output. Before recording, stop and rewind the tape or cue the record.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!self.capturing(),egui::Button::new("Adjust levels again")).clicked() { self.locked=false;self.locked_check=None;self.command(serde_json::json!({"kind":"reset"})); }
                    });
                }
                }
                if recording_screen && self.mode!="record" {
                    ui.label("1. Stop and rewind the tape, or cue the record. Keep the player stopped.");
                    ui.label("2. Start recording and choose a new WAV filename. Wait for the recording message, then press Play.");
                        if ui.add_enabled(self.ready(),egui::Button::new(RichText::new("Start side recording…").color(TARGET))).clicked()
                            && let Some(path)=rfd::FileDialog::new().set_title("Save untouched side recording").set_file_name("recording-side.wav").add_filter("PCM WAV", &["wav"]).save_file() {
                                self.stop_preview();self.pending=true;self.take=Some(path.clone());
                                self.command(serde_json::json!({"kind":"record","path":path}));
                            }
                }
                if self.mode == "record" {
                    ui.separator();
                    ui.heading(RichText::new("Recording — start playback now").color(TARGET));
                    ui.monospace(format!("{} elapsed · automatic stop at 2 hours",puredub_core::time(self.levels.writing_seconds)));
                    if let Some(path)=&self.take { ui.small(path.display().to_string()); }
                    if ui.button("Stop and open recording").clicked() { self.pending=true;self.command(serde_json::json!({"kind":"stop"})); }
                }

            }
            ui.add_space(16.0);
            let details_key=crate::section_shortcut(ui,egui::Key::D);
            let details=egui::CollapsingHeader::new("Input details · Alt+D").id_salt("capture_input_details").show(ui,|ui| {
                egui::Grid::new("capture_configuration").num_columns(2).spacing([20.0,8.0]).show(ui,|ui| {
                    ui.label("Connection");ui.label(if self.connected {"Connected"}else if self.connecting {"Connecting"}else{"Not connected"});ui.end_row();
                    ui.label("Driver");ui.label(if self.driver.is_empty(){"Not selected"}else{&self.driver});ui.end_row();
                    ui.label("Inputs");ui.label(if self.channels.is_empty(){"1 + 2".into()}else{self.channels.join(" / ")});ui.end_row();
                    ui.label("Capture format");ui.label("Stereo · 24-bit / 48 kHz");ui.end_row();
                    ui.label("Check since reset");ui.monospace(elapsed(self.levels.seconds));ui.end_row();
                });
                if self.connected {
                    ui.add_space(12.0);
                    egui::Grid::new("capture_measurements").striped(true).num_columns(4).spacing([20.0,8.0]).show(ui,|ui| {
                        for label in ["Channel","Live (dBFS)","Peak since reset (dBFS)","Clipped samples"] {ui.label(RichText::new(label).strong());}ui.end_row();
                        for (ch,label) in ["Left / input 1","Right / input 2"].iter().enumerate() {
                            ui.label(*label);ui.monospace(format!("{:.1}",db(self.levels.current[ch])));ui.monospace(format!("{:.1}",db(self.levels.peaks[ch])));ui.monospace(self.levels.clipped[ch].to_string());ui.end_row();
                        }
                    });
                if ui.add_enabled(!self.capturing(),egui::Button::new("Disconnect input")).clicked() {
                    self.session=None; self.connected=false;self.locked=false;self.locked_check=None;self.levels=Update::default();self.stop_preview();self.note="Input disconnected.".into();
                }
                }
                ui.add_space(8.0);
                ui.label("Input path: Windows ASIO. No automatic gain or processing.");
                ui.label("Lock remembers this check; it does not control the knobs. Ten seconds is a baseline, not a guarantee for the whole side.");
            });
            crate::section_focus(&details.header_response,details_key,"Alt+D focuses input details. Tab between controls; Space opens sections.");
            if self.connecting { ui.spinner(); }
            if !self.note.is_empty() { ui.add_space(8.0);ui.label(&self.note); }
            if let Some(error)=&self.error {
                ui.colored_label(HOT,if error.starts_with("WAV saved,") {"Recording saved. The level-check file could not be saved; see details below."}else if self.connected {"Audio operation failed. Stop playback and retry; reconnect the input if needed."}else{"Could not connect to the input. Check the interface and ASIO driver, then retry."});
                egui::CollapsingHeader::new("Error details").show(ui,|ui|{ui.label(error);});
            }
        });
    }
}

fn meter(ui: &mut egui::Ui, value: f32, peak: f32) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), egui::Sense::hover());
    response.on_hover_text("Live peak level; the thin marker holds the highest peak since reset. Cyan band: −18 to −6 dBFS.");
    let x = |db: f32| rect.left() + ((db + 60.0) / 60.0).clamp(0.0, 1.0) * rect.width();
    let p = ui.painter();
    p.rect_filled(rect, 3.0, Color32::from_rgb(10, 18, 25));
    p.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(x(-18.0), rect.top()),
            egui::pos2(x(-6.0), rect.bottom()),
        ),
        0.0,
        Color32::from_rgb(32, 84, 91),
    );
    let color = if value > -1.0 {
        Color32::from_rgb(255, 150, 140)
    } else if value > -6.0 {
        Color32::from_rgb(243, 182, 108)
    } else {
        Color32::from_rgb(97, 217, 221)
    };
    let bar = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(0.0, 7.0),
        egui::pos2(x(value), rect.bottom() - 7.0),
    );
    p.rect_filled(bar, 0.0, color);
    p.line_segment(
        [
            egui::pos2(x(peak), rect.top() + 2.0),
            egui::pos2(x(peak), rect.bottom() - 2.0),
        ],
        egui::Stroke::new(2.0_f32, Color32::WHITE),
    );
    for tick in [-60.0, -36.0, -18.0, -6.0, 0.0] {
        p.text(
            egui::pos2(x(tick), rect.center().y),
            if tick == 0.0 {
                egui::Align2::RIGHT_CENTER
            } else {
                egui::Align2::LEFT_CENTER
            },
            format!("{tick:.0}"),
            egui::FontId::monospace(10.0),
            Color32::from_rgb(230, 238, 242),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn amplitude(db: f32) -> i32 {
        (8_388_608.0 * 10f32.powf(db / 20.0)) as i32
    }
    #[test]
    fn lock_requires_a_completed_stereo_check_and_never_locks_itself() {
        let mut setup = Setup {
            connected: true,
            ..Default::default()
        };
        setup.levels.peaks = [amplitude(-12.0); 2];
        setup.levels.seconds = 9.99;
        assert!(!setup.can_lock());
        setup.levels.seconds = 10.0;
        assert!(setup.can_lock());
        assert!(!setup.locked);
        assert!(!setup.ready());
        setup.locked = true;
        assert!(setup.ready());
        setup.pending = true;
        assert!(!setup.can_lock());
        assert!(!setup.ready());
        setup.locked = false;
        setup.pending = false;
        setup.levels.clipped[1] = 1;
        assert!(!setup.can_lock());
        setup.levels.clipped = [0, 0];
        setup.levels.peaks[0] = 0;
        assert!(!setup.can_lock());
        setup.levels.peaks = [amplitude(-12.0); 2];
        setup.connected = false;
        assert!(!setup.can_lock());
        setup.fail("Disconnected".into());
        setup.connected = true;
        assert!(
            !setup.can_lock(),
            "Reconnect must not reuse the previous input check"
        );
    }
    #[test]
    fn level_guidance_catches_silence_clipping_imbalance_and_headroom() {
        assert_eq!(elapsed(55707.0), "15:28:27");
        let mut setup = Setup {
            connected: true,
            ..Default::default()
        };
        assert!(setup.lock_reason().contains("both inputs"));
        setup.levels.peaks = [amplitude(-12.0); 2];
        assert!(setup.lock_reason().starts_with("Keep playing"));
        setup.levels.seconds = 10.0;
        assert!(setup.lock_reason().starts_with("Baseline check complete"));
        setup.levels.clipped[0] = 1;
        assert!(setup.lock_reason().contains("Reset the check"));
        assert!(guidance([0, 0], [0, 0], 20.0).0.starts_with("Waiting"));
        assert!(
            guidance([amplitude(-12.0); 2], [0, 1], 20.0)
                .0
                .starts_with("Clipping occurred")
        );
        assert!(
            guidance([amplitude(-12.0), amplitude(-25.0)], [0, 0], 20.0)
                .0
                .starts_with("Channels differ")
        );
        assert!(
            guidance([amplitude(-3.0); 2], [0, 0], 20.0)
                .0
                .starts_with("A little hot")
        );
        assert!(
            guidance([amplitude(-25.0); 2], [0, 0], 20.0)
                .0
                .starts_with("A little quiet")
        );
        assert!(
            guidance([amplitude(-12.0); 2], [0, 0], 3.0)
                .0
                .starts_with("Levels look")
        );
        assert!(
            guidance([amplitude(-12.0); 2], [0, 0], 10.0)
                .0
                .starts_with("Good headroom")
        );
    }
}
