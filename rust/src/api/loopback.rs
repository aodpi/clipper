//! Captures audio for the recording and streams each source to ffmpeg as raw
//! f32le PCM over a local TCP socket. ffmpeg resamples and mixes them into
//! one stereo track. Which sources are used depends on [`AudioOptions`]:
//!
//! * Game and other audio: what the default output devices play (WASAPI
//!   loopback, via cpal). Two devices are captured (once if they're the
//!   same): the default device, where games and most apps play, and the
//!   default *communication* device, where voice apps like Discord may play.
//!   Capturing every device instead would double audio when a mixer such as
//!   SteelSeries Sonar or Voicemeeter forwards its virtual devices to the
//!   real headphones.
//! * Only one of game / other audio: per-app capture of the game's process,
//!   or of everything except it (see `process_loopback`).
//! * Microphone: the default input device.
//!
//! WASAPI loopback delivers nothing while a device is silent, so each writer
//! pads with zeros to keep its audio timeline in step with the video.

use anyhow::{anyhow, bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use std::any::Any;
use std::collections::VecDeque;
use std::io::{ErrorKind, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::process_loopback::{self, GameTracker, Mode, ProcessCapture};

/// Slack kept between capture and write so callback jitter doesn't turn into
/// zero-padded gaps (crackles) while audio is playing.
const LATENCY: Duration = Duration::from_millis(60);
/// If a device clock runs ahead of the wall clock, drop audio beyond this backlog.
const MAX_BACKLOG: Duration = Duration::from_millis(200);
const TICK: Duration = Duration::from_millis(10);
const OUTPUT_RATE: u32 = 48_000;

type Queue = Arc<Mutex<VecDeque<f32>>>;
/// Starts a capture that fills the queue. Returns it (kept alive until the
/// source stops) with its sample rate and channel count.
type Opener = Box<dyn FnOnce(Queue) -> Result<(Box<dyn Any>, u32, u16)> + Send>;

/// Which audio goes into the recording.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AudioOptions {
    /// The game: the app last seen fullscreen in front.
    pub game: bool,
    /// Everything else that plays: voice chat, music, the browser...
    pub other: bool,
    pub microphone: bool,
}

/// All audio sources of one recording.
pub(crate) struct Loopback {
    sources: Vec<Source>,
    /// Declared after `sources` so it stops after them.
    _game: Option<GameTracker>,
}

impl Loopback {
    /// Opens the sources `options` asks for. A source that can't be opened is
    /// skipped; returns None if none could be. Also returns a line per source
    /// for the log (opened or skipped, and why). `log` is the file the game
    /// tracker appends to.
    pub(crate) fn start(options: AudioOptions, log: PathBuf) -> (Option<Self>, Vec<String>) {
        let mut sources = Vec::new();
        let mut report = Vec::new();
        let mut game = None;

        match (options.game, options.other) {
            (true, true) => match output_devices() {
                Ok(devices) => {
                    for device in devices {
                        let label = format!("\"{device}\"");
                        add(&mut sources, &mut report, &label, Box::new(move |q| {
                            let (s, r, c) = open_stream(&device, q, false)?;
                            Ok((Box::new(s) as Box<dyn Any>, r, c))
                        }));
                    }
                }
                Err(e) => report.push(format!("audio: skipped output audio: {e:#}")),
            },
            (false, false) => report.push("audio: game and other audio are off".into()),
            (only_game, _) => {
                let tracker = GameTracker::start(log);
                let pid = tracker.pid();
                let (mode, label) = if only_game {
                    (Mode::GameOnly, "game audio")
                } else {
                    (Mode::AllButGame, "all audio except the game")
                };
                add(&mut sources, &mut report, label, Box::new(move |q| {
                    let capture = ProcessCapture::start(mode, pid, q)?;
                    Ok((
                        Box::new(capture) as Box<dyn Any>,
                        process_loopback::RATE,
                        process_loopback::CHANNELS,
                    ))
                }));
                game = Some(tracker);
            }
        }

        if options.microphone {
            match cpal::default_host().default_input_device() {
                Some(device) => {
                    let label = format!("microphone \"{device}\"");
                    add(&mut sources, &mut report, &label, Box::new(move |q| {
                        let (s, r, c) = open_stream(&device, q, true)?;
                        Ok((Box::new(s) as Box<dyn Any>, r, c))
                    }));
                }
                None => report.push("audio: skipped microphone: no input device".into()),
            }
        }

        if sources.is_empty() {
            return (None, report);
        }
        (Some(Self { sources, _game: game }), report)
    }

    /// ffmpeg arguments: one input per source (to be placed after the video
    /// input, which must be input 0), then a filter graph that mixes them into
    /// stereo and the `-map` for the result.
    pub(crate) fn ffmpeg_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        for s in &self.sources {
            args.extend([
                "-f".into(), "f32le".into(),
                "-ar".into(), s.rate.to_string(),
                "-ac".into(), s.channels.to_string(),
                "-thread_queue_size".into(), "1024".into(),
                "-i".into(), format!("tcp://127.0.0.1:{}", s.port),
            ]);
        }

        let n = self.sources.len();
        let mut graph = String::new();
        for i in 0..n {
            graph.push_str(&format!(
                "[{}:a]aresample={OUTPUT_RATE},aformat=sample_fmts=fltp:channel_layouts=stereo[a{i}];",
                i + 1
            ));
        }
        let out = if n == 1 {
            graph.pop(); // trailing ';'
            "[a0]".to_string()
        } else {
            for i in 0..n {
                graph.push_str(&format!("[a{i}]"));
            }
            // normalize=0: keep each source at its own volume instead of
            // dividing everything by the number of sources.
            graph.push_str(&format!("amix=inputs={n}:normalize=0:duration=longest[aout]"));
            "[aout]".to_string()
        };

        args.extend(["-filter_complex".into(), graph, "-map".into(), "0:v".into(), "-map".into(), out]);
        args
    }
}

fn add(sources: &mut Vec<Source>, report: &mut Vec<String>, label: &str, open: Opener) {
    match Source::start(open) {
        Ok(s) => {
            report.push(format!("audio: recording {label} ({} Hz, {} ch)", s.rate, s.channels));
            sources.push(s);
        }
        Err(e) => report.push(format!("audio: skipped {label}: {e:#}")),
    }
}

/// The default and default communication output devices.
fn output_devices() -> Result<Vec<cpal::Device>> {
    let wanted = default_render_device_ids();
    if wanted.is_empty() {
        bail!("No default audio output device");
    }
    Ok(cpal::default_host()
        .output_devices()
        .context("Could not list audio output devices")?
        .filter(|d| d.id().is_ok_and(|id| wanted.iter().any(|w| w == id.id())))
        .collect())
}

/// One audio source (a capture filling a queue) plus a thread that serves
/// its audio to ffmpeg over TCP.
struct Source {
    rate: u32,
    channels: u16,
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Source {
    fn start(open: Opener) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .context("Could not open a local audio socket")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();

        let stop = Arc::new(AtomicBool::new(false));
        let (fmt_tx, fmt_rx) = mpsc::channel::<Result<(u32, u16)>>();
        let stop_flag = stop.clone();

        // The capture is created and kept on this thread, so it never has to
        // cross threads (cpal streams can't).
        let thread = thread::Builder::new()
            .name("clipper-audio".into())
            .spawn(move || {
                let queue: Queue = Arc::new(Mutex::new(VecDeque::new()));
                let (capture, rate, channels) = match open(queue.clone()) {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = fmt_tx.send(Err(e));
                        return;
                    }
                };
                let _ = fmt_tx.send(Ok((rate, channels)));

                let Some(conn) = accept(&listener, &stop_flag) else { return };
                // Drop anything captured before ffmpeg connected.
                queue.lock().unwrap().clear();
                pump(conn, &queue, rate, channels, &stop_flag);
                drop(capture);
            })
            .context("Could not start the audio thread")?;

        let (rate, channels) = fmt_rx
            .recv()
            .map_err(|_| anyhow!("The audio thread exited unexpectedly"))??;

        Ok(Self { rate, channels, port, stop, thread: Some(thread) })
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Endpoint IDs of the default render device for the console (games, most
/// apps) and communications (voice chat) roles, without duplicates.
fn default_render_device_ids() -> Vec<String> {
    use windows::Win32::Media::Audio::{
        eCommunications, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    // On a fresh thread so COM setup never clashes with the caller's thread.
    thread::spawn(|| unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let mut ids = Vec::new();
        if let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        {
            for role in [eConsole, eCommunications] {
                let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, role) else { continue };
                let Ok(pwstr) = device.GetId() else { continue };
                let id = pwstr.to_string();
                CoTaskMemFree(Some(pwstr.0 as _));
                if let Ok(id) = id {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        if inited {
            CoUninitialize();
        }
        ids
    })
    .join()
    .unwrap_or_default()
}

/// Waits for ffmpeg to connect, giving up if asked to stop.
fn accept(listener: &TcpListener, stop: &AtomicBool) -> Option<TcpStream> {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((conn, _)) => {
                // Accepted sockets inherit non-blocking mode on Windows.
                conn.set_nonblocking(false).ok()?;
                let _ = conn.set_nodelay(true);
                return Some(conn);
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(20)),
            Err(_) => return None,
        }
    }
    None
}

/// Opens a capture stream on `device`: loopback of an output device, or a
/// microphone when `input` is true.
fn open_stream(device: &cpal::Device, queue: Queue, input: bool) -> Result<(cpal::Stream, u32, u16)> {
    let supported = if input {
        device.default_input_config().context("Could not read the microphone format")?
    } else {
        device.default_output_config().context("Could not read the audio output format")?
    };
    let format = supported.sample_format();
    let config = supported.config();
    let rate = config.sample_rate;
    let channels = config.channels;

    // Errors here are glitch notices (e.g. a dropped buffer) or the device
    // going away; either way the writer just pads with silence.
    let on_error = |_| {};
    let stream = match format {
        SampleFormat::F32 => device.build_input_stream(
            config,
            move |data: &[f32], _: &_| queue.lock().unwrap().extend(data.iter().copied()),
            on_error,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            config,
            move |data: &[i16], _: &_| {
                queue.lock().unwrap().extend(data.iter().map(|&s| f32::from(s) / 32768.0))
            },
            on_error,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream(
            config,
            move |data: &[i32], _: &_| {
                queue.lock().unwrap().extend(data.iter().map(|&s| s as f32 / 2_147_483_648.0))
            },
            on_error,
            None,
        ),
        other => return Err(anyhow!("Unsupported audio sample format: {other:?}")),
    }
    .context("Could not open audio capture")?;
    stream.play().context("Could not start audio capture")?;
    Ok((stream, rate, channels))
}

/// Writes exactly `rate` frames per wall-clock second to ffmpeg: captured
/// audio when there is some, silence otherwise.
fn pump(
    mut out: impl Write,
    queue: &Mutex<VecDeque<f32>>,
    rate: u32,
    channels: u16,
    stop: &AtomicBool,
) {
    let ch = usize::from(channels);
    let max_backlog = (MAX_BACKLOG.as_secs_f64() * f64::from(rate)) as usize * ch;
    let start = Instant::now() + LATENCY;
    let mut written_frames: u64 = 0;
    let mut buf: Vec<u8> = Vec::new();

    while !stop.load(Ordering::Relaxed) {
        thread::sleep(TICK);
        let now = Instant::now();
        if now < start {
            continue;
        }
        let target = ((now - start).as_secs_f64() * f64::from(rate)) as u64;
        let frames = (target - written_frames) as usize;
        if frames == 0 {
            continue;
        }
        let wanted = frames * ch;

        buf.clear();
        buf.reserve(wanted * 4);
        {
            let mut q = queue.lock().unwrap();
            // Device clock drifting ahead: discard the oldest excess.
            if q.len() > wanted + max_backlog {
                let excess = q.len() - wanted - max_backlog;
                let excess = excess - excess % ch;
                q.drain(..excess);
            }
            let take = q.len().min(wanted);
            let take = take - take % ch;
            for s in q.drain(..take) {
                buf.extend_from_slice(&s.to_le_bytes());
            }
        }
        buf.resize(wanted * 4, 0); // pad with silence (0.0f32 is all-zero bytes)

        if out.write_all(&buf).is_err() {
            return; // ffmpeg went away
        }
        written_frames += frames as u64;
    }
}
