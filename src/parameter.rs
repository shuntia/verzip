use std::path::{Path, PathBuf};

#[derive(Clone)]
pub enum Parameter {
    Ffmpeg(FFJob),
    Magick(MagickJob),
    Unknown(Vec<PathBuf>),
    Uninit,
}

/* ----------------------------- Common building blocks ----------------------------- */

#[derive(Clone, Debug)]
pub enum PathPatternKind {
    /// printf-style: "frame_%04d.png"
    Sequence { start_number: u32 },
    /// ffmpeg input: "-pattern_type glob -i '*.png'"
    Glob,
    /// ffmpeg input: "-strftime 1 -i 'frame_%Y-%m-%d.png'"
    Strftime,
}

#[derive(Clone, Debug)]
pub enum PathSpec {
    File(PathBuf),
    Pattern {
        template: String,
        kind: PathPatternKind,
    },
    /// e.g. "pipe:0", "pipe:1"
    Pipe {
        spec: String,
    },
    /// e.g. "decklink:Device", "avfoundation:0:1", "dshow:..."
    Device {
        spec: String,
    },
    None,
}

impl Default for PathSpec {
    fn default() -> Self {
        Self::None
    }
}

impl From<&Path> for PathSpec {
    fn from(value: &Path) -> Self {
        Self::File(value.to_path_buf())
    }
}

impl From<PathBuf> for PathSpec {
    fn from(value: PathBuf) -> Self {
        Self::File(value)
    }
}

#[derive(Clone, Debug, Default)]
pub struct MetadataKV {
    pub key: String,
    pub value: String,
}

/* ---------------------------------- Stream select --------------------------------- */

#[derive(Clone, Debug)]
pub enum StreamSelector {
    Best,                // default ffmpeg behavior
    Index(usize),        // 0,1,2...
    TypeVideo(usize),    // nth video
    TypeAudio(usize),    // nth audio
    TypeSubtitle(usize), // nth sub
    Program { program_id: i32 },
    All, // map everything
}

/* ---------------------------------- HW accel -------------------------------------- */

#[derive(Clone, Debug)]
pub enum HWAccel {
    Auto,
    NVDEC { device: Option<String> }, // e.g. "cuda:0"
    VAAPI { device: Option<String> }, // e.g. "/dev/dri/renderD128"
    QSV,
    VideoToolbox,
    None,
}

impl Default for HWAccel {
    fn default() -> Self {
        Self::Auto
    }
}

/* --------------------------------- Global flags ----------------------------------- */

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Quiet,
    Panic,
    Fatal,
    Error,
    Warning,
    Info,
    Verbose,
    Debug,
    Trace,
}

#[derive(Clone, Debug, Default)]
pub struct GlobalFlags {
    pub overwrite: bool,   // -y
    pub hide_banner: bool, // -hide_banner
    pub no_stdin: bool,    // -nostdin
    pub loglevel: Option<LogLevel>,
    pub stats_period_sec: Option<f32>, // -stats_period
    pub copy_ts: bool,                 // -copyts
    pub start_at_zero: bool,           // -start_at_zero
    pub shortest: bool,                // -shortest
    pub extra: Vec<String>,            // passthrough (last)
}

/* --------------------------------- Input options ---------------------------------- */

#[derive(Clone, Debug, Default)]
pub struct InputOptions {
    pub format: Option<String>,    // -f <demuxer>
    pub seek_pre: Option<String>,  // -ss before -i
    pub duration: Option<String>,  // -t (as input limit)
    pub probesize: Option<String>, // e.g. "50M"
    pub analyzeduration: Option<String>,
    pub framerate: Option<f64>,    // images → video input rate
    pub start_number: Option<u32>, // image seq
    pub pattern_type_glob: bool,   // input glob
    pub strftime: bool,            // input strftime
    pub hwaccel: HWAccel,
    pub stream_selectors: Vec<StreamSelector>, // for fine-grained -map 0:v:0 style
    pub extra: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct InputSpec {
    pub source: PathSpec,
    pub opts: InputOptions,
}

impl From<PathSpec> for InputSpec {
    fn from(value: PathSpec) -> Self {
        Self {
            source: value,
            opts: InputOptions::default(),
        }
    }
}

impl From<PathBuf> for InputSpec {
    fn from(value: PathBuf) -> Self {
        PathSpec::from(value).into()
    }
}

/* --------------------------------- Output options --------------------------------- */

#[derive(Clone, Debug)]
pub enum RateControl {
    CRF(u8), // x264/x265
    VBR {
        bitrate_k: u32,
    }, // average bitrate (kbps)
    CBR {
        bitrate_k: u32,
        maxrate_k: Option<u32>,
        bufsize_k: Option<u32>,
    },
    QP(u8), // constant QP
    Lossless,
}

#[derive(Clone, Debug)]
pub enum RcPass {
    One,
    First,
    Second { stats_file: PathBuf },
}

#[derive(Clone, Debug)]
pub struct VideoCodec {
    pub name: String, // "libx264", "libx265", "libvpx-vp9", "copy"
    pub rc: Option<RateControl>,
    pub preset: Option<String>, // "slow","medium","p1"... (codec-specific)
    pub tune: Option<String>,
    pub profile: Option<String>, // "high","main","main10", etc.
    pub level: Option<String>,
    pub pix_fmt: Option<String>, // "yuv420p","yuv444p10le", etc.
    pub gop: Option<u32>,        // -g
    pub keyint_min: Option<u32>,
    pub b_frames: Option<u32>,
    pub refs: Option<u32>,
    pub fps: Option<f64>,           // -r (output)
    pub colorspace: Option<String>, // -colorspace
    pub color_primaries: Option<String>,
    pub color_trc: Option<String>,
    pub sar: Option<String>, // -aspect or setsar filter
    pub threads: Option<u32>,
    pub pass: Option<RcPass>,
    pub hwaccel: Option<HWAccel>,       // NVENC/QSV/VTB encoders
    pub bitstream_filters: Vec<String>, // e.g. "h264_metadata=..."
    pub extra: Vec<String>,
}

impl Default for VideoCodec {
    fn default() -> Self {
        Self {
            name: "copy".into(),
            rc: None,
            preset: None,
            tune: None,
            profile: None,
            level: None,
            pix_fmt: None,
            gop: None,
            keyint_min: None,
            b_frames: None,
            refs: None,
            fps: None,
            colorspace: None,
            color_primaries: None,
            color_trc: None,
            sar: None,
            threads: None,
            pass: None,
            hwaccel: None,
            bitstream_filters: vec![],
            extra: vec![],
        }
    }
}

#[derive(Clone, Debug)]
pub enum AudioVBR {
    On,
    Off,
}

#[derive(Clone, Debug)]
pub struct AudioCodec {
    pub name: String, // "aac","libopus","flac","copy"
    pub bitrate_k: Option<u32>,
    pub vbr: Option<AudioVBR>,          // codec-specific (e.g., AAC TVBR)
    pub q: Option<u8>,                  // quality scale for some codecs
    pub sample_rate: Option<u32>,       // -ar
    pub channels: Option<u32>,          // -ac
    pub channel_layout: Option<String>, // "stereo","5.1","7.1"
    pub sample_fmt: Option<String>,     // "s16","fltp","s32p"
    pub dynaudnorm: bool,               // common ask; implement via -af or loudnorm
    pub loudnorm: bool,                 // EBU R128
    pub bitstream_filters: Vec<String>,
    pub extra: Vec<String>,
}
impl Default for AudioCodec {
    fn default() -> Self {
        Self {
            name: "copy".into(),
            bitrate_k: None,
            vbr: None,
            q: None,
            sample_rate: None,
            channels: None,
            channel_layout: None,
            sample_fmt: None,
            dynaudnorm: false,
            loudnorm: false,
            bitstream_filters: vec![],
            extra: vec![],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SubtitleCodec {
    pub name: Option<String>,    // "mov_text","ass","copy", or None to drop
    pub burn_in: bool,           // burn into video via filter
    pub charenc: Option<String>, // -sub_charenc
    pub extra: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct FilterGraph {
    /// Simple per-stream filters
    pub vf: Option<String>,
    pub af: Option<String>,
    /// Cross-stream graphs with labeled pads; requires explicit -map
    pub filter_complex: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct MuxOptions {
    pub format: Option<String>,   // -f (e.g., "mp4","matroska","image2")
    pub movflags_faststart: bool, // -movflags +faststart
    pub max_muxing_queue: Option<u32>,
    pub segment: Option<SegmentOptions>,
    pub hls: Option<HlsOptions>,
    pub dash: Option<DashOptions>,
    pub metadata: Vec<MetadataKV>, // -metadata key=val
    pub chapters: Option<PathBuf>, // import file
    pub extra: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct SegmentOptions {
    pub time_sec: f32,               // -segment_time
    pub format_options: Vec<String>, // -segment_format_options
    pub wrap: Option<u32>,           // -segment_wrap
    pub playlist: Option<PathBuf>,   // m3u8 path if desired
    pub reset_timestamps: bool,      // -reset_timestamps 1
}

#[derive(Clone, Debug, Default)]
pub struct HlsOptions {
    pub time_sec: f32,          // -hls_time
    pub list_size: Option<u32>, // -hls_list_size
    pub flags: Vec<String>,     // -hls_flags
    pub segment_type: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct DashOptions {
    pub seg_duration: f32,        // -seg_duration
    pub window_size: Option<u32>, // -window_size
    pub extra: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct OutputOptions {
    pub video: Option<VideoCodec>,
    pub audio: Option<AudioCodec>,
    pub subtitle: Option<SubtitleCodec>,
    pub filters: FilterGraph,
    pub maps: Vec<String>, // raw -map entries if provided
    pub shortest: bool,    // also in Global but exposed here for clarity
    pub extra: Vec<String>,
    pub mux: MuxOptions,
}

#[derive(Clone, Debug)]
pub struct OutputSpec {
    pub target: PathSpec,
    pub opts: OutputOptions,
}

impl From<&Path> for OutputSpec {
    fn from(value: &Path) -> Self {
        Self {
            target: value.into(),
            opts: OutputOptions::default(),
        }
    }
}

/* -------------------------------- Master ffmpeg job -------------------------------- */

#[derive(Clone, Debug, Default)]
pub struct FFJob {
    pub globals: GlobalFlags,
    pub inputs: Vec<InputSpec>,
    pub outputs: Vec<OutputSpec>,
    /// Machine-readable progress: -progress pipe:1
    pub want_progress: bool,
}

/* --------------------------- ImageMagick (magick) job ------------------------------ */

#[derive(Clone, Debug)]
pub enum MagickOperation {
    Resize(String),     // "-resize 1920x1080" or "50%"
    Quality(u8),        // "-quality 85"
    Colorspace(String), // "-colorspace Gray"
    Strip,              // "-strip"
    Filter(String),     // "-filter Lanczos" (global) or specific ops e.g. "-blur 1x2"
    SetDelayCs(f32),    // "-delay <centiseconds per frame>"
    Background(String), // "-background none/white/#hex"
    Ext(String),        // any extra pair or unary option
}

#[derive(Clone, Debug, Default)]
pub struct MagickJob {
    pub inputs: Vec<PathSpec>, // file or pattern; IM handles seq/glob internally
    pub ops: Vec<MagickOperation>,
    pub output: PathSpec, // file or "%04d" pattern; use "-scene" to set start
    pub scene_start: Option<u32>,
    pub format_hint: Option<String>, // "-format" if needed
    pub extra: Vec<String>,          // passthrough options
}

/* --------------------------- Lowering: skeleton examples --------------------------- */

pub trait ToArgv {
    /// Produce argv for a specific executable (e.g. "ffmpeg" or "magick").
    fn to_argv(&self) -> Vec<String>;
}

/* Minimal, you’ll extend this deterministically over time. */
impl ToArgv for FFJob {
    fn to_argv(&self) -> Vec<String> {
        let mut a = Vec::<String>::new();
        a.push("-hide_banner".into());
        if self.globals.no_stdin {
            a.push("-nostdin".into());
        }
        if self.globals.overwrite {
            a.push("-y".into());
        }
        if let Some(ll) = &self.globals.loglevel {
            a.extend([
                "-loglevel".into(),
                match ll {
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
                .into(),
            ]);
        }
        if let Some(s) = self.globals.stats_period_sec {
            a.extend(["-stats_period".into(), s.to_string()]);
        }
        if self.want_progress {
            a.extend(["-progress".into(), "pipe:1".into()]);
        }

        // Inputs (note: order matters)
        for inp in &self.inputs {
            if let Some(f) = &inp.opts.format {
                a.extend(["-f".into(), f.clone()]);
            }
            if let Some(ss) = &inp.opts.seek_pre {
                a.extend(["-ss".into(), ss.clone()]);
            }
            if let Some(fr) = inp.opts.framerate {
                a.extend(["-framerate".into(), fr.to_string()]);
            }
            if let Some(n) = inp.opts.start_number {
                a.extend(["-start_number".into(), n.to_string()]);
            }
            if inp.opts.pattern_type_glob {
                a.extend(["-pattern_type".into(), "glob".into()]);
            }
            if inp.opts.strftime {
                a.extend(["-strftime".into(), "1".into()]);
            }
            if let Some(pb) = &inp.opts.probesize {
                a.extend(["-probesize".into(), pb.clone()]);
            }
            if let Some(ad) = &inp.opts.analyzeduration {
                a.extend(["-analyzeduration".into(), ad.clone()]);
            }
            a.extend(inp.opts.extra.clone());

            match &inp.source {
                PathSpec::File(p) => {
                    a.extend(["-i".into(), p.display().to_string()]);
                }
                PathSpec::Pattern { template, .. } => {
                    a.extend(["-i".into(), template.clone()]);
                }
                PathSpec::Pipe { spec } => {
                    a.extend(["-i".into(), spec.clone()]);
                }
                PathSpec::Device { spec } => {
                    a.extend(["-i".into(), spec.clone()]);
                }
                PathSpec::None => {
                    panic!("PathSpec::None encountered while lowering FF input");
                }
            }
            if let Some(t) = &inp.opts.duration {
                a.extend(["-t".into(), t.clone()]);
            }
        }

        // Global-ish flags that impact mux/ts behavior
        if self.globals.copy_ts {
            a.push("-copyts".into());
        }
        if self.globals.start_at_zero {
            a.push("-start_at_zero".into());
        }
        if self.globals.shortest {
            a.push("-shortest".into());
        }

        // Outputs (repeatable)
        for out in &self.outputs {
            // Filtergraph first (so codec picks see negotiated formats)
            if let Some(vf) = &out.opts.filters.vf {
                a.extend(["-vf".into(), vf.clone()]);
            }
            if let Some(af) = &out.opts.filters.af {
                a.extend(["-af".into(), af.clone()]);
            }
            if let Some(fc) = &out.opts.filters.filter_complex {
                a.extend(["-filter_complex".into(), fc.clone()]);
            }

            // Stream mapping (optional)
            for m in &out.opts.maps {
                a.extend(["-map".into(), m.clone()]);
            }

            // Video
            if let Some(v) = &out.opts.video {
                a.extend(["-c:v".into(), v.name.clone()]);
                if let Some(rc) = &v.rc {
                    match rc {
                        RateControl::CRF(vv) => a.extend(["-crf".into(), vv.to_string()]),
                        RateControl::VBR { bitrate_k } => {
                            a.extend(["-b:v".into(), format!("{bitrate_k}k")])
                        }
                        RateControl::CBR {
                            bitrate_k,
                            maxrate_k,
                            bufsize_k,
                        } => {
                            a.extend(["-b:v".into(), format!("{bitrate_k}k")]);
                            if let Some(m) = maxrate_k {
                                a.extend(["-maxrate".into(), format!("{m}k")]);
                            }
                            if let Some(b) = bufsize_k {
                                a.extend(["-bufsize".into(), format!("{b}k")]);
                            }
                        }
                        RateControl::QP(qp) => a.extend(["-qp".into(), qp.to_string()]),
                        RateControl::Lossless => { /* codec-specific handling later */ }
                    }
                }
                if let Some(p) = &v.preset {
                    a.extend(["-preset".into(), p.clone()]);
                }
                if let Some(t) = &v.tune {
                    a.extend(["-tune".into(), t.clone()]);
                }
                if let Some(pr) = &v.profile {
                    a.extend(["-profile:v".into(), pr.clone()]);
                }
                if let Some(lv) = &v.level {
                    a.extend(["-level".into(), lv.clone()]);
                }
                if let Some(pf) = &v.pix_fmt {
                    a.extend(["-pix_fmt".into(), pf.clone()]);
                }
                if let Some(fps) = v.fps {
                    a.extend(["-r".into(), fps.to_string()]);
                }
                if let Some(g) = v.gop {
                    a.extend(["-g".into(), g.to_string()]);
                }
                if let Some(k) = v.keyint_min {
                    a.extend(["-keyint_min".into(), k.to_string()]);
                }
                if let Some(b) = v.b_frames {
                    a.extend(["-bf".into(), b.to_string()]);
                }
                if let Some(r) = v.refs {
                    a.extend(["-refs".into(), r.to_string()]);
                }
                if let Some(th) = v.threads {
                    a.extend(["-threads".into(), th.to_string()]);
                }
                if let Some(cs) = &v.colorspace {
                    a.extend(["-colorspace".into(), cs.clone()]);
                }
                if let Some(cp) = &v.color_primaries {
                    a.extend(["-color_primaries".into(), cp.clone()]);
                }
                if let Some(ct) = &v.color_trc {
                    a.extend(["-color_trc".into(), ct.clone()]);
                }
                for bsf in &v.bitstream_filters {
                    a.extend(["-bsf:v".into(), bsf.clone()]);
                }
                a.extend(v.extra.clone());
            } else {
                // default: don't write video
                a.push("-vn".into());
            }

            // Audio
            if let Some(au) = &out.opts.audio {
                a.extend(["-c:a".into(), au.name.clone()]);
                if let Some(br) = au.bitrate_k {
                    a.extend(["-b:a".into(), format!("{br}k")]);
                }
                if let Some(sr) = au.sample_rate {
                    a.extend(["-ar".into(), sr.to_string()]);
                }
                if let Some(ac) = au.channels {
                    a.extend(["-ac".into(), ac.to_string()]);
                }
                if let Some(cl) = &au.channel_layout {
                    a.extend(["-channel_layout".into(), cl.clone()]);
                }
                if let Some(sf) = &au.sample_fmt {
                    a.extend(["-sample_fmt".into(), sf.clone()]);
                }
                if au.dynaudnorm {
                    a.extend(["-af".into(), "dynaudnorm".into()]);
                }
                if au.loudnorm {
                    a.extend(["-af".into(), "loudnorm".into()]);
                }
                for bsf in &au.bitstream_filters {
                    a.extend(["-bsf:a".into(), bsf.clone()]);
                }
                a.extend(au.extra.clone());
            } else {
                a.push("-an".into());
            }

            // Subtitles
            if let Some(s) = &out.opts.subtitle {
                if s.burn_in {
                    // typical burn-in path: "-filter_complex [0:v][0:s]overlay"
                    // leave as advanced; when provided, rely on filter_complex in opts
                } else if let Some(name) = &s.name {
                    a.extend(["-c:s".into(), name.clone()]);
                } else {
                    a.push("-sn".into()); // drop subtitles
                }
                if let Some(ch) = &s.charenc {
                    a.extend(["-sub_charenc".into(), ch.clone()]);
                }
                a.extend(s.extra.clone());
            }

            // Muxing
            if let Some(fmt) = &out.opts.mux.format {
                a.extend(["-f".into(), fmt.clone()]);
            }
            if out.opts.mux.movflags_faststart {
                a.extend(["-movflags".into(), "+faststart".into()]);
            }
            if let Some(q) = out.opts.mux.max_muxing_queue {
                a.extend(["-max_muxing_queue_size".into(), q.to_string()]);
            }
            for kv in &out.opts.mux.metadata {
                a.extend(["-metadata".into(), format!("{}={}", kv.key, kv.value)]);
            }
            a.extend(out.opts.mux.extra.clone());

            // Target path / pattern
            match &out.target {
                PathSpec::File(p) => a.push(p.display().to_string()),
                PathSpec::Pattern { template, .. } => a.push(template.clone()),
                PathSpec::Pipe { spec } => a.push(spec.clone()),
                PathSpec::Device { spec } => a.push(spec.clone()),
                PathSpec::None => {
                    panic!("PathSpec::None encountered while lowering FF output");
                }
            }
        }

        // Trailing global extras last
        a.extend(self.globals.extra.clone());
        a
    }
}

impl ToArgv for MagickJob {
    fn to_argv(&self) -> Vec<String> {
        let mut a = Vec::<String>::new();
        // input
        for i in &self.inputs {
            match &i {
                PathSpec::File(p) => a.push(p.display().to_string()),
                PathSpec::Pattern { template, .. } => a.push(template.clone()),
                PathSpec::Pipe { spec } => a.push(spec.clone()),
                PathSpec::Device { spec } => a.push(spec.clone()),
                PathSpec::None => {
                    panic!("PathSpec::None encountered while lowering Magick input");
                }
            }
        }
        // ops
        for op in &self.ops {
            match op {
                MagickOperation::Resize(g) => a.extend(["-resize".into(), g.clone()]),
                MagickOperation::Quality(q) => a.extend(["-quality".into(), q.to_string()]),
                MagickOperation::Colorspace(cs) => a.extend(["-colorspace".into(), cs.clone()]),
                MagickOperation::Strip => a.push("-strip".into()),
                MagickOperation::Filter(f) => a.extend(["-filter".into(), f.clone()]),
                MagickOperation::SetDelayCs(cs) => a.extend(["-delay".into(), cs.to_string()]),
                MagickOperation::Background(b) => a.extend(["-background".into(), b.clone()]),
                MagickOperation::Ext(x) => a.push(x.clone()),
            }
        }
        if let Some(n) = self.scene_start {
            a.extend(["-scene".into(), n.to_string()]);
        }
        if let Some(f) = &self.format_hint {
            a.extend(["-format".into(), f.clone()]);
        }
        a.extend(self.extra.clone());
        // output
        match &self.output {
            PathSpec::File(p) => a.push(p.display().to_string()),
            PathSpec::Pattern { template, .. } => a.push(template.clone()),
            PathSpec::Pipe { spec } => a.push(spec.clone()),
            PathSpec::Device { spec } => a.push(spec.clone()),
            PathSpec::None => {
                panic!("PathSpec::None encountered while lowering Magick output");
            }
        }
        a
    }
}
