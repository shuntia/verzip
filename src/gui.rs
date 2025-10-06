use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};

use eframe::{App, CreationContext};
use egui::{
    Button, CentralPanel, CollapsingHeader, ComboBox, ScrollArea, TextEdit, TopBottomPanel,
};
use egui_file_dialog::{DialogState, FileDialog};
use log::info;
use tokio::runtime::Runtime;

use crate::parameter::{
    FFJob, InputSpec, LogLevel, OutputOptions, OutputSpec, Parameter, PathSpec, ToArgv,
};

pub struct MainApp {
    current_params: Parameter,
    dialog: Option<FileDialog>,
    dialog_kind: Option<DialogKind>,
    ffmpeg_output_path: String,
    magick_output_path: String,
    jobs: Vec<Child>,
    rt: Runtime,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogKind {
    InputPick,
    FfmpegOutput,
    MagickOutput,
}

impl App for MainApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {}
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll_dialog(ctx);

        match self.current_params {
            Parameter::Unknown(_) => self.select_backend(ctx, frame),
            Parameter::Uninit => self.update_uninit(ctx, frame),
            Parameter::Ffmpeg(_) => self.update_ffmpeg(ctx, frame),
            Parameter::Magick(_) => self.update_magick(ctx, frame),
        }
    }
}

impl Default for MainApp {
    fn default() -> Self {
        Self {
            current_params: Parameter::Uninit,
            dialog: None,
            dialog_kind: None,
            ffmpeg_output_path: String::new(),
            magick_output_path: String::new(),
            jobs: Vec::new(),
            rt: Runtime::new().expect("Failed to build tokio async runtime"),
        }
    }
}

impl MainApp {
    pub fn new(_cc: &CreationContext) -> Self {
        // TODO: change default themes?
        Self::default()
    }
    fn update_uninit(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        CentralPanel::default().show(ctx, |ui| match self.current_params {
            Parameter::Uninit => {
                ui.heading("Please select a file or folder.");
                if ui.button("Open file...").clicked() && self.dialog.is_none() {
                    let mut dialog = FileDialog::new()
                        .id("File selector")
                        .title("Select file/folder to convert");
                    dialog.pick_multiple();
                    self.dialog = Some(dialog);
                    self.dialog_kind = Some(DialogKind::InputPick);
                    info!("picking inputs");
                }
                if matches!(self.dialog_kind, Some(DialogKind::InputPick)) {
                    ui.label("File dialog open…");
                }
            }
            _ => unreachable!(),
        });
    }
    fn update_ffmpeg(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let job = match &mut self.current_params {
            Parameter::Ffmpeg(job) => job,
            _ => unreachable!(),
        };

        self.jobs.retain_mut(|el| el.try_wait().unwrap().is_none());

        Self::ensure_ffmpeg_defaults(job);

        TopBottomPanel::new(egui::panel::TopBottomSide::Bottom, "execute").show(ctx, |ui| {
            let button = Button::new("Execute");
            let button = ui.add_enabled(self.jobs.is_empty(), button);
            if button.clicked() {
                info!("Executing: ffmpeg {}", job.to_argv().join(" "));
                let mut command = Command::new("ffmpeg");
                command.args(job.to_argv());
                command
                    .stderr(Stdio::piped())
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped());
                self.jobs.push(command.spawn().unwrap());
            }
        });

        CentralPanel::default().show(ctx, |ui| {
            ui.heading("FFmpeg job");
            ui.separator();

            ui.label("Inputs");
            ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                for (idx, input) in job.inputs.iter().enumerate() {
                    ui.label(format!(
                        "{}: {}",
                        idx + 1,
                        Self::describe_path_spec(&input.source)
                    ));
                }
            });

            ui.separator();

            ui.heading("Output");
            let raw_display_path = if self.ffmpeg_output_path.is_empty() {
                job.outputs
                    .first()
                    .map(|out| Self::describe_path_spec(&out.target))
                    .unwrap_or_else(|| "".to_string())
            } else {
                self.ffmpeg_output_path.clone()
            };
            let display_path = if raw_display_path.is_empty() {
                "<no output selected>".to_string()
            } else {
                raw_display_path
            };
            ui.horizontal(|ui| {
                ui.label(display_path);
                if ui.button("Choose…").clicked() && self.dialog.is_none() {
                    let mut dialog = FileDialog::new()
                        .id("Output selector")
                        .title("Select output destination");
                    dialog.save_file();
                    self.dialog = Some(dialog);
                    self.dialog_kind = Some(DialogKind::FfmpegOutput);
                }
            });

            ui.separator();

            CollapsingHeader::new("Advanced")
                .default_open(false)
                .show(ui, |ui| {
                    ui.heading("Global");
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut job.globals.overwrite, "Overwrite (-y)");
                        ui.checkbox(&mut job.globals.hide_banner, "Hide banner");
                        ui.checkbox(&mut job.globals.no_stdin, "No stdin");
                        ui.checkbox(&mut job.want_progress, "Emit progress");
                        ui.checkbox(&mut job.globals.copy_ts, "Copy timestamps");
                        ui.checkbox(&mut job.globals.start_at_zero, "Start at zero");
                        ui.checkbox(&mut job.globals.shortest, "Shortest");
                    });

                    ui.horizontal(|ui| {
                        ui.label("Log level");
                        let loglevel = &mut job.globals.loglevel;
                        let selected = loglevel
                            .as_ref()
                            .map(|lvl| Self::log_level_label(lvl))
                            .unwrap_or("auto");
                        ComboBox::from_id_salt("ffmpeg_log_level")
                            .selected_text(selected)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(loglevel, None, "auto");
                                for (label, value) in Self::log_level_options().into_iter() {
                                    ui.selectable_value(loglevel, Some(value), label);
                                }
                            });
                    });

                    ui.separator();
                    ui.heading("Streams");

                    if let Some(output) = job.outputs.first_mut() {
                        let mut video_enabled = output.opts.video.is_some();
                        if ui.checkbox(&mut video_enabled, "Include video").changed() {
                            if video_enabled {
                                output.opts.video.get_or_insert_with(Default::default);
                            } else {
                                output.opts.video = None;
                            }
                        }
                        if let Some(video) = output.opts.video.as_mut() {
                            let mut codec = video.name.clone();
                            if ui
                                .add(
                                    TextEdit::singleline(&mut codec)
                                        .hint_text("Video codec (e.g. libx264)"),
                                )
                                .changed()
                            {
                                video.name = codec;
                            }
                        }

                        ui.separator();

                        let mut audio_enabled = output.opts.audio.is_some();
                        if ui.checkbox(&mut audio_enabled, "Include audio").changed() {
                            if audio_enabled {
                                output.opts.audio.get_or_insert_with(Default::default);
                            } else {
                                output.opts.audio = None;
                            }
                        }
                        if let Some(audio) = output.opts.audio.as_mut() {
                            let mut codec = audio.name.clone();
                            if ui
                                .add(
                                    TextEdit::singleline(&mut codec)
                                        .hint_text("Audio codec (e.g. aac)"),
                                )
                                .changed()
                            {
                                audio.name = codec;
                            }
                        }
                    }

                    ui.separator();

                    ui.heading("Command preview");
                    if job
                        .outputs
                        .iter()
                        .any(|out| matches!(out.target, PathSpec::None))
                    {
                        ui.label("Set an output path to preview the command.");
                    } else {
                        ui.monospace(job.to_argv().join(" "));
                    }
                });
        });
    }
    fn update_magick(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let job = match &mut self.current_params {
            Parameter::Magick(job) => job,
            _ => unreachable!(),
        };

        CentralPanel::default().show(ctx, |ui| {
            ui.heading("ImageMagick job");
            ui.separator();

            ui.label("Inputs");
            ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                for (idx, input) in job.inputs.iter().enumerate() {
                    ui.label(format!("{}: {}", idx + 1, Self::describe_path_spec(input)));
                }
            });

            ui.separator();

            ui.heading("Output");
            let raw_display_path = if self.magick_output_path.is_empty() {
                Self::describe_path_spec(&job.output)
            } else {
                self.magick_output_path.clone()
            };
            let display_path = if raw_display_path.is_empty() {
                "<no output selected>".to_string()
            } else {
                raw_display_path
            };
            ui.horizontal(|ui| {
                ui.label(display_path);
                if ui.button("Choose…").clicked() && self.dialog.is_none() {
                    let mut dialog = FileDialog::new()
                        .id("Magick output selector")
                        .title("Select output destination");
                    dialog.save_file();
                    self.dialog = Some(dialog);
                    self.dialog_kind = Some(DialogKind::MagickOutput);
                }
            });

            ui.separator();

            CollapsingHeader::new("Advanced")
                .default_open(false)
                .show(ui, |ui| {
                    ui.heading("Operations");
                    if job.ops.is_empty() {
                        ui.label("No operations configured yet.");
                    } else {
                        for op in &job.ops {
                            ui.label(format!("- {:?}", op));
                        }
                    }

                    ui.separator();
                    ui.heading("Command preview");
                    if matches!(job.output, PathSpec::None) {
                        ui.label("Set an output path to preview the command.");
                    } else {
                        ui.monospace(job.to_argv().join(" "));
                    }
                });
        });
    }
    fn poll_dialog(&mut self, ctx: &egui::Context) {
        let mut close_dialog = false;
        let mut picked_inputs: Option<Vec<PathBuf>> = None;
        let mut picked_output: Option<(DialogKind, PathBuf)> = None;

        if let (Some(kind), Some(dialog)) = (self.dialog_kind, self.dialog.as_mut()) {
            dialog.update(ctx);

            if matches!(dialog.state(), DialogState::Closed | DialogState::Cancelled) {
                close_dialog = true;
            } else {
                match kind {
                    DialogKind::InputPick => {
                        if let Some(selected) = dialog.picked_multiple() {
                            let collected =
                                selected.into_iter().map(PathBuf::from).collect::<Vec<_>>();
                            picked_inputs = Some(collected);
                            close_dialog = true;
                        }
                    }
                    DialogKind::FfmpegOutput | DialogKind::MagickOutput => {
                        if let Some(path) = dialog.picked() {
                            picked_output = Some((kind, path.to_path_buf()));
                            close_dialog = true;
                        }
                    }
                }
            }
        }

        if let Some(selected) = picked_inputs {
            if !selected.is_empty() {
                self.handle_input_selection(selected);
            }
        }

        if let Some((kind, path)) = picked_output {
            self.apply_output_selection(kind, path);
        }

        if close_dialog {
            self.dialog = None;
            self.dialog_kind = None;
        }
    }
    fn handle_input_selection(&mut self, selected: Vec<PathBuf>) {
        if selected.is_empty() {
            return;
        }

        let backend = select_backend(selected[0].as_path());
        self.ffmpeg_output_path.clear();
        self.magick_output_path.clear();

        match backend {
            BackendSelect::Ffmpeg => {
                let inputs: Vec<InputSpec> = selected.iter().cloned().map(Into::into).collect();
                let mut job = FFJob {
                    inputs,
                    ..Default::default()
                };
                job.outputs
                    .push(Self::default_ffmpeg_output_spec(&job.inputs));
                self.current_params = Parameter::Ffmpeg(job);
            }
            BackendSelect::Magick => {
                let inputs: Vec<PathSpec> = selected.iter().cloned().map(Into::into).collect();
                let mut job = crate::parameter::MagickJob {
                    inputs,
                    ..Default::default()
                };
                job.output = PathSpec::None;
                self.current_params = Parameter::Magick(job);
            }
            BackendSelect::Unknown => {
                self.current_params = Parameter::Unknown(selected);
            }
        }
    }
    fn apply_output_selection(&mut self, kind: DialogKind, path: PathBuf) {
        match kind {
            DialogKind::InputPick => {}
            DialogKind::FfmpegOutput => {
                let path_string = path.display().to_string();
                self.ffmpeg_output_path = path_string;
                if let Parameter::Ffmpeg(job) = &mut self.current_params {
                    Self::ensure_ffmpeg_defaults(job);
                    if let Some(out) = job.outputs.first_mut() {
                        out.target = PathSpec::from(path);
                    }
                }
            }
            DialogKind::MagickOutput => {
                let path_string = path.display().to_string();
                self.magick_output_path = path_string;
                if let Parameter::Magick(job) = &mut self.current_params {
                    job.output = PathSpec::from(path);
                }
            }
        }
    }
    fn ensure_ffmpeg_defaults(job: &mut FFJob) {
        if job.outputs.is_empty() {
            job.outputs
                .push(Self::default_ffmpeg_output_spec(&job.inputs));
        }
    }
    fn default_ffmpeg_output_spec(inputs: &[InputSpec]) -> OutputSpec {
        let (mut include_video, mut include_audio) = Self::infer_stream_defaults(inputs);
        if include_video {
            include_audio = true;
        }
        if !include_video && !include_audio {
            include_video = true;
            include_audio = true;
        }

        let mut opts = OutputOptions::default();
        if include_video {
            opts.video = Some(Default::default());
        }
        if include_audio {
            opts.audio = Some(Default::default());
        }

        OutputSpec {
            target: PathSpec::None,
            opts,
        }
    }
    fn infer_stream_defaults(inputs: &[InputSpec]) -> (bool, bool) {
        if let Some(first) = inputs.first() {
            match &first.source {
                PathSpec::File(path) => {
                    Self::classify_extension(path.extension().and_then(|s| s.to_str()))
                }
                PathSpec::Pattern { .. } | PathSpec::Pipe { .. } | PathSpec::Device { .. } => {
                    (true, true)
                }
                PathSpec::None => (true, true),
            }
        } else {
            (true, true)
        }
    }
    fn classify_extension(ext: Option<&str>) -> (bool, bool) {
        if let Some(ext) = ext.map(|e| e.to_ascii_lowercase()) {
            let ext = ext.as_str();
            const VIDEO_EXT: &[&str] = &[
                "mp4", "mkv", "mov", "webm", "avi", "m4v", "mpg", "mpeg", "flv", "wmv", "gif",
                "hevc", "ts", "m2ts",
            ];
            const AUDIO_EXT: &[&str] = &[
                "mp3", "wav", "flac", "aac", "ogg", "oga", "opus", "m4a", "wma", "aiff", "alac",
            ];

            let is_video = VIDEO_EXT.contains(&ext);
            let is_audio = AUDIO_EXT.contains(&ext);
            if is_video && is_audio {
                return (true, true);
            }
            if is_video {
                return (true, true);
            }
            if is_audio {
                return (false, true);
            }
        }
        (true, true)
    }
    fn describe_path_spec(spec: &PathSpec) -> String {
        match spec {
            PathSpec::File(path) => path.display().to_string(),
            PathSpec::Pattern { template, .. } => template.clone(),
            PathSpec::Pipe { spec } => spec.clone(),
            PathSpec::Device { spec } => spec.clone(),
            PathSpec::None => "<unset>".into(),
        }
    }
    fn log_level_label(level: &LogLevel) -> &'static str {
        match level {
            LogLevel::Quiet => "quiet",
            LogLevel::Panic => "panic",
            LogLevel::Fatal => "fatal",
            LogLevel::Error => "error",
            LogLevel::Warning => "warning",
            LogLevel::Info => "info",
            LogLevel::Verbose => "verbose",
            LogLevel::Debug => "debug",
            LogLevel::Trace => "trace",
        }
    }
    fn log_level_options() -> Vec<(&'static str, LogLevel)> {
        vec![
            ("quiet", LogLevel::Quiet),
            ("panic", LogLevel::Panic),
            ("fatal", LogLevel::Fatal),
            ("error", LogLevel::Error),
            ("warning", LogLevel::Warning),
            ("info", LogLevel::Info),
            ("verbose", LogLevel::Verbose),
            ("debug", LogLevel::Debug),
            ("trace", LogLevel::Trace),
        ]
    }
    fn select_backend(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let job = Arc::new(Mutex::new(None));
        CentralPanel::default().show(ctx, |ui| match &mut self.current_params {
            Parameter::Unknown(inputs) => {
                ui.heading("Failed to select backend");
                ui.label("Select a backend below");
                ui.menu_button("Select Backend", |ui| {
                    if ui.button("FFmpeg").clicked() {
                        let mut job = job.lock().unwrap();
                        *job = Some(FFJob::default());
                        job.as_mut().unwrap().inputs = inputs
                            .into_iter()
                            .map(|el| InputSpec::from(el.clone()))
                            .collect();
                    }
                });
            }
            _ => unreachable!(),
        });
        if let Some(j) = job.lock().unwrap().take() {
            self.current_params = Parameter::Ffmpeg(j);
            self.ffmpeg_output_path.clear();
            self.magick_output_path.clear();
        }
    }
}
enum BackendSelect {
    Ffmpeg,
    Magick,
    Unknown,
}

fn select_backend(p: &Path) -> BackendSelect {
    if let Some(s) = p.extension() {
        if let Some(s) = s.to_str() {
            match s {
                "mp4" | "mkv" | "mov" | "gif" | "mp3" | "webm" | "hevc" => BackendSelect::Ffmpeg,
                "png" | "tiff" | "bmp" | "pdf" | "jpg" | "jpeg" | "ico" | "svg" | "heic"
                | "webp" => BackendSelect::Magick,
                _ => BackendSelect::Unknown,
            }
        } else {
            BackendSelect::Unknown
        }
    } else {
        BackendSelect::Unknown
    }
}
