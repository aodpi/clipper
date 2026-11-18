use anyhow::{bail, Context, Result};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;

use crate::api::ffmpeg_command::{ffmpeg_command, spawn_tied};
use crate::frb_generated::StreamSink;

/// Only one export runs at a time; a new one waits for the previous to stop.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
static CANCELLED: AtomicBool = AtomicBool::new(false);

/// Fraction of the size budget spent on audio + video bitrate. The rest is
/// headroom for the container and x264 missing its target slightly.
const BUDGET_FILL: f64 = 0.92;
/// Below this the video turns to mush; ask the user to trim instead.
const MIN_VIDEO_KBPS: f64 = 150.0;

/// Re-encodes `[start_ms, end_ms)` of `clip_path` into `out_path` so the file
/// lands under `target_bytes` (e.g. Discord's upload limit).
///
/// Uses two-pass x264 so the size is hit reliably. Resolution and frame rate
/// are lowered automatically when the bitrate budget is small. Progress is
/// reported on `sink` from 0.0 to 1.0. The stream closes when the file is
/// ready, or errors if the export failed or was cancelled.
pub fn export_for_discord(
    sink: StreamSink<f64>,
    ffmpeg_path: String,
    clip_path: String,
    out_path: String,
    start_ms: u32,
    end_ms: u32,
    target_bytes: u64,
) -> Result<()> {
    if end_ms <= start_ms {
        bail!("The clip is empty");
    }
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    CANCELLED.store(false, Ordering::SeqCst);

    let duration_ms = end_ms - start_ms;
    let plan = Plan::for_budget(target_bytes, duration_ms)?;

    let out = PathBuf::from(&out_path);
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir).context("Could not create the export folder")?;
    }
    let temp = out.with_extension("part.mp4");
    let passlog = out.with_extension("passlog");

    let result = (|| -> Result<()> {
        let ffmpeg = Path::new(&ffmpeg_path);
        let null_out = if cfg!(windows) { "NUL" } else { "/dev/null" };

        // Pass 1: analysis only, no audio, output discarded.
        run_pass(ffmpeg, &clip_path, start_ms, duration_ms, &plan, &passlog, 1, null_out.as_ref(), &sink, 0.0, 0.5)?;
        // Pass 2: the real encode.
        run_pass(ffmpeg, &clip_path, start_ms, duration_ms, &plan, &passlog, 2, &temp, &sink, 0.5, 1.0)?;

        if !temp.exists() {
            bail!("ffmpeg didn't produce a file");
        }
        let _ = fs::remove_file(&out);
        fs::rename(&temp, &out)?;
        Ok(())
    })();

    cleanup_passlog(&passlog);
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    } else {
        let _ = sink.add(1.0);
    }
    result
}

/// Stops the export that's currently running, if any.
pub fn cancel_discord_export() {
    CANCELLED.store(true, Ordering::SeqCst);
}

struct Plan {
    video_kbps: u32,
    audio_kbps: u32,
    max_height: u32,
    max_fps: u32,
}

impl Plan {
    fn for_budget(target_bytes: u64, duration_ms: u32) -> Result<Self> {
        let seconds = duration_ms as f64 / 1000.0;
        let total_kbps = target_bytes as f64 * 8.0 * BUDGET_FILL / seconds / 1000.0;
        let audio_kbps = if total_kbps > 1500.0 { 128 } else if total_kbps > 600.0 { 96 } else { 64 };
        let video_kbps = total_kbps - audio_kbps as f64;
        if video_kbps < MIN_VIDEO_KBPS {
            bail!(
                "This clip is too long for that size. Trim it to under {} seconds and try again.",
                max_seconds(target_bytes, audio_kbps)
            );
        }
        // Rough x264 sweet spots: spending few bits on a big frame looks worse
        // than spending them on a smaller one.
        let (max_height, max_fps) = match video_kbps {
            v if v >= 8000.0 => (1080, 60),
            v if v >= 4500.0 => (1080, 30),
            v if v >= 2500.0 => (720, 30),
            v if v >= 1000.0 => (540, 30),
            _ => (360, 30),
        };
        Ok(Self { video_kbps: video_kbps as u32, audio_kbps, max_height, max_fps })
    }
}

fn max_seconds(target_bytes: u64, audio_kbps: u32) -> u32 {
    let kbits = target_bytes as f64 * 8.0 * BUDGET_FILL / 1000.0;
    (kbits / (MIN_VIDEO_KBPS + audio_kbps as f64)) as u32
}

#[allow(clippy::too_many_arguments)]
fn run_pass(
    ffmpeg: &Path,
    clip_path: &str,
    start_ms: u32,
    duration_ms: u32,
    plan: &Plan,
    passlog: &Path,
    pass: u8,
    output: &Path,
    sink: &StreamSink<f64>,
    progress_from: f64,
    progress_to: f64,
) -> Result<()> {
    let video_kbps = plan.video_kbps.to_string();
    let mut cmd = ffmpeg_command(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostats", "-y"])
        .args(["-progress", "pipe:1"])
        .args(["-ss", &seconds(start_ms), "-i"])
        .arg(clip_path)
        .args(["-t", &seconds(duration_ms)])
        .args(["-vf", &format!("scale=-2:'min(ih,{})'", plan.max_height)])
        .args(["-fpsmax", &plan.max_fps.to_string()])
        .args(["-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p"])
        .args(["-b:v", &format!("{video_kbps}k")])
        .args(["-maxrate", &format!("{}k", plan.video_kbps * 3 / 2)])
        .args(["-bufsize", &format!("{}k", plan.video_kbps * 2)])
        .args(["-pass", &pass.to_string(), "-passlogfile"])
        .arg(passlog);
    if pass == 1 {
        cmd.args(["-an", "-f", "null"]);
    } else {
        cmd.args(["-c:a", "aac", "-b:a", &format!("{}k", plan.audio_kbps)])
            .args(["-movflags", "+faststart"]);
    }
    cmd.arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = spawn_tied(&mut cmd).context("Could not launch ffmpeg")?;

    // Drain stderr on its own thread so ffmpeg never blocks on a full pipe.
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let errors = thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });

    let stdout = child.stdout.take().expect("stdout is piped");
    let total_us = duration_ms as f64 * 1000.0;
    for line in BufReader::new(stdout).lines() {
        if CANCELLED.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Cancelled");
        }
        let Ok(line) = line else { break };
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<f64>().ok()) {
            let fraction = (us / total_us).clamp(0.0, 1.0);
            let _ = sink.add(progress_from + (progress_to - progress_from) * fraction);
        }
    }

    let status = child.wait()?;
    if CANCELLED.load(Ordering::SeqCst) {
        bail!("Cancelled");
    }
    if !status.success() {
        let errors = errors.join().unwrap_or_default();
        bail!("Conversion failed: {}", errors.trim());
    }
    Ok(())
}

fn cleanup_passlog(passlog: &Path) {
    // x264 writes `<passlog>-0.log` and `<passlog>-0.log.mbtree`.
    let base = passlog.to_string_lossy();
    for suffix in ["-0.log", "-0.log.mbtree", "-0.log.temp", "-0.log.mbtree.temp"] {
        let _ = fs::remove_file(format!("{base}{suffix}"));
    }
}

fn seconds(ms: u32) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}
