//! Captures what the default output devices are playing (WASAPI loopback, via
//! cpal) and streams each one to ffmpeg as raw f32le PCM over a local TCP
//! socket. ffmpeg resamples and mixes them into one stereo track.
//!
//! Two devices are captured (once if they're the same): the default device,
//! where games and most apps play, and the default *communication* device,
//! where voice apps like Discord play by default. Capturing every device
//! instead would double audio when a mixer such as SteelSeries Sonar or
//! Voicemeeter forwards its virtual devices to the real headphones.
//! Loopback only sees what is *played*, so microphones are never included.
//!
//! WASAPI loopback delivers nothing while a device is silent, so each writer
//! pads with zeros to keep its audio timeline in step with the video.

use anyhow::{anyhow, bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use std::collections::VecDeque;
use std::io::{ErrorKind, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Slack kept between capture and write so callback jitter doesn't turn into
/// zero-padded gaps (crackles) while audio is playing.
const LATENCY: Duration = Duration::from_millis(60);
/// If a device clock runs ahead of the wall clock, drop audio beyond this backlog.
const MAX_BACKLOG: Duration = Duration::from_millis(200);
const TICK: Duration = Duration::from_millis(10);
const OUTPUT_RATE: u32 = 48_000;

/// Loopback capture of all active output devices.
pub(crate) struct Loopback {
    sources: Vec<Source>,
}

impl Loopback {
    /// Opens the default and default communication output devices. Fails
    /// only if neither could be opened. Returns the capture plus a line per
    /// device for the log (opened or skipped, and why).
    pub(crate) fn start() -> Result<(Self, Vec<String>)> {
        let wanted = default_render_device_ids();
        if wanted.is_empty() {
            bail!("No default audio output device");
        }
        let host = cpal::default_host();
        let devices: Vec<_> = host
            .output_devices()
            .context("Could not list audio output devices")?
            .filter(|d| d.id().is_ok_and(|id| wanted.iter().any(|w| w == id.id())))
            .collect();

        let mut sources = Vec::new();
        let mut report = Vec::new();
        for device in devices {
            let name = device.to_string();
            match Source::start(device) {
                Ok(s) => {
                    report.push(format!("audio: recording \"{name}\" ({} Hz, {} ch)", s.rate, s.channels));
                    sources.push(s);
                }
                Err(e) => report.push(format!("audio: skipped \"{name}\": {e:#}")),
            }
        }
        if sources.is_empty() {
            bail!("No audio output device could be recorded");
        }
        Ok((Self { sources }, report))
    }

    /// ffmpeg arguments: one input per device (to be placed after the video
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
            // normalize=0: keep each device at its own volume instead of
            // dividing everything by the number of devices.
            graph.push_str(&format!("amix=inputs={n}:normalize=0:duration=longest[aout]"));
            "[aout]".to_string()
        };

        args.extend(["-filter_complex".into(), graph, "-map".into(), "0:v".into(), "-map".into(), out]);
        args
    }
}

/// One output device: a cpal loopback stream plus a thread that serves its
/// audio to ffmpeg over TCP.
struct Source {
    rate: u32,
    channels: u16,
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Source {
    fn start(device: cpal::Device) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .context("Could not open a local audio socket")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();

        let stop = Arc::new(AtomicBool::new(false));
        let (fmt_tx, fmt_rx) = mpsc::channel::<Result<(u32, u16)>>();
        let stop_flag = stop.clone();

        // The cpal stream is created and kept on this thread, so it never has
        // to cross threads.
        let thread = thread::Builder::new()
            .name("clipper-loopback".into())
            .spawn(move || {
                let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
                let (stream, rate, channels) = match open_stream(&device, queue.clone()) {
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
                drop(stream);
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

fn open_stream(
    device: &cpal::Device,
    queue: Arc<Mutex<VecDeque<f32>>>,
) -> Result<(cpal::Stream, u32, u16)> {
    let supported = device
        .default_output_config()
        .context("Could not read the audio output format")?;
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
    .context("Could not open loopback audio capture")?;
    stream.play().context("Could not start loopback audio capture")?;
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
