use anyhow::{anyhow, bail, Context, Result};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::api::ffmpeg_command::{ffmpeg_command, spawn_tied};
use crate::api::loopback::{AudioOptions, Loopback};

const SEGMENT_SECONDS: u32 = 1;

struct Recorder {
    child: Child,
    /// Audio feeding ffmpeg over local sockets; None if all of it is turned
    /// off or none could be opened. Must outlive `child` (see stop_buffer).
    _audio: Option<Loopback>,
    ffmpeg: PathBuf,
    buffer_dir: PathBuf,
    seconds: u32,
    /// When this recording session began; identifies the session so a slow
    /// save never updates the state of a newer one.
    started: Instant,
    /// End time (seconds on ffmpeg's timeline) of the last segment put into a
    /// clip, so the next clip starts where the previous one ended.
    last_saved_end: Option<f64>,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

pub fn detect_encoder(ffmpeg_path: String) -> String {
    for encoder in ["h264_nvenc", "h264_amf", "h264_qsv"] {
        let works = ffmpeg_command(Path::new(&ffmpeg_path))
            .args([
                "-hide_banner", "-loglevel", "error",
                "-f", "lavfi", "-i", "color=black:s=640x360:d=0.2",
                "-c:v", encoder, "-f", "null", "-",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if works {
            return encoder.to_string();
        }
    }
    "libx264".to_string()
}

pub fn start_buffer(
    ffmpeg_path: String,
    buffer_dir: String,
    seconds: u32,
    fps: u32,
    encoder: String,
    game_audio: bool,
    other_audio: bool,
    microphone: bool,
) -> Result<()> {
    let mut guard = RECORDER.lock().unwrap();
    if guard.is_some() {
        bail!("The replay buffer is already running");
    }

    let ffmpeg = PathBuf::from(ffmpeg_path);
    let dir = PathBuf::from(buffer_dir);
    fs::create_dir_all(&dir).context("Could not create the buffer folder")?;
    clear_buffer_files(&dir);

    let keep = seconds.div_ceil(SEGMENT_SECONDS) + 1; // segments listed in the csv
    let wrap = keep + 4; // extra files so we never read one ffmpeg is rewriting
    let gop = fps * SEGMENT_SECONDS;

    let mut log = File::create(dir.join("ffmpeg.log")).context("Could not create ffmpeg.log")?;

    // Audio is best effort: without any source we still record video.
    let options = AudioOptions { game: game_audio, other: other_audio, microphone };
    // Game changes are logged to their own file: ffmpeg writes to
    // ffmpeg.log through a handle of its own and would overwrite them.
    let game_log = dir.join("audio.log");
    let _ = File::create(&game_log);
    let (audio, report) = Loopback::start(options, game_log);
    for line in report {
        let _ = writeln!(log, "{line}");
    }
    if audio.is_none() {
        let _ = writeln!(log, "audio: none, recording video only");
    }

    let mut args: Vec<String> = vec![
        "-hide_banner".into(), "-loglevel".into(), "error".into(), "-y".into(),
        "-f".into(), "lavfi".into(),
        "-i".into(), format!("ddagrab=output_idx=0:framerate={fps}"),
    ];
    if let Some(a) = &audio {
        args.extend(a.ffmpeg_args());
    }

    // ddagrab outputs frames that live on the GPU (D3D11). NVENC and AMF take
    // them directly; QSV needs them mapped; the CPU encoder needs them downloaded.
    match encoder.as_str() {
        "h264_qsv" => args.extend(["-vf".into(), "hwmap=derive_device=qsv,format=qsv".into()]),
        "libx264" => args.extend(["-vf".into(), "hwdownload,format=bgra".into()]),
        _ => {}
    }

    args.extend(["-c:v".into(), encoder.clone()]);
    match encoder.as_str() {
        "libx264" => args.extend(
            ["-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p"].map(String::from),
        ),
        _ => args.extend(["-b:v", "15M", "-maxrate", "20M", "-bufsize", "30M"].map(String::from)),
    }
    if encoder == "h264_nvenc" {
        args.extend(["-preset", "p4", "-forced-idr", "1"].map(String::from));
    }

    args.extend([
        "-g".into(), gop.to_string(),
    ]);
    if audio.is_some() {
        args.extend(["-c:a", "aac", "-b:a", "160k"].map(String::from));
    } else {
        args.push("-an".into());
    }
    args.extend([
        "-f".into(), "segment".into(),
        "-segment_time".into(), SEGMENT_SECONDS.to_string(),
        "-segment_wrap".into(), wrap.to_string(),
        "-segment_format".into(), "mpegts".into(),
        "-segment_list".into(), path_str(&dir.join("segments.csv")),
        "-segment_list_type".into(), "csv".into(),
        "-segment_list_size".into(), keep.to_string(),
        // No -reset_timestamps: segments share one continuous timeline, so
        // save_clip can join the raw .ts files with the fast concat protocol.
        path_str(&dir.join("seg%03d.ts")),
    ]);

    let mut child = spawn_tied(
        ffmpeg_command(&ffmpeg)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::from(log)),
    )
    .context("Could not launch ffmpeg")?;

    sleep(Duration::from_millis(1500));
    if let Some(status) = child.try_wait()? {
        let details = fs::read_to_string(dir.join("ffmpeg.log")).unwrap_or_default();
        bail!("ffmpeg stopped right away ({status}): {}", details.trim());
    }

    *guard = Some(Recorder {
        child,
        _audio: audio,
        ffmpeg,
        buffer_dir: dir,
        seconds,
        started: Instant::now(),
        last_saved_end: None,
    });
    Ok(())
}

pub fn save_clip(output_dir: String) -> Result<String> {
    let (ffmpeg, dir, seconds, started, last_saved_end) = {
        let mut guard = RECORDER.lock().unwrap();
        let rec = guard.as_mut().ok_or_else(|| anyhow!("The replay buffer is not running"))?;
        if let Some(status) = rec.child.try_wait()? {
            *guard = None;
            bail!("The recorder stopped unexpectedly ({status}). See ffmpeg.log in the buffer folder.");
        }
        (rec.ffmpeg.clone(), rec.buffer_dir.clone(), rec.seconds, rec.started, rec.last_saved_end)
    };

    let t0 = Instant::now();
    let list_path = dir.join("segments.csv");
    let before = read_segment_list(&list_path);
    let mut segments = before.clone();
    let deadline = Instant::now() + Duration::from_secs(u64::from(SEGMENT_SECONDS) * 3);
    while Instant::now() < deadline {
        sleep(Duration::from_millis(100));
        let now = read_segment_list(&list_path);
        if !now.is_empty() && now.last() != before.last() {
            segments = now;
            break;
        }
    }
    let waited = t0.elapsed();
    if segments.is_empty() {
        bail!("The buffer is still filling up. Try again in a second.");
    }

    // Clips are sequential: skip segments already saved in an earlier clip.
    if let Some(last) = last_saved_end {
        segments.retain(|line| segment_end(line).map_or(true, |end| end > last + 1e-3));
    }
    if segments.is_empty() {
        bail!("Nothing new to save since the last clip.");
    }

    let needed = seconds.div_ceil(SEGMENT_SECONDS) as usize;
    let start = segments.len().saturating_sub(needed);
    let chosen = &segments[start..];
    let new_end = chosen.iter().rev().find_map(|line| segment_end(line));
    // MPEG-TS segments can be joined byte for byte; the concat protocol probes
    // the stream once instead of opening and probing every file like the concat
    // demuxer does (about 3.5x faster). Names are relative, so run in `dir`.
    let names: Vec<&str> = chosen
        .iter()
        .map(|line| line.split(',').next().unwrap_or_default())
        .collect();
    let input = format!("concat:{}", names.join("|"));

    let out_dir = PathBuf::from(output_dir);
    fs::create_dir_all(&out_dir).context("Could not create the clips folder")?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let out_path = out_dir.join(format!("clip_{stamp}.mp4"));

    let t_concat = Instant::now();
    let output = ffmpeg_command(&ffmpeg)
        .current_dir(&dir)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&input)
        .args(["-c", "copy", "-movflags", "+faststart"])
        .arg(&out_path)
        .stdin(Stdio::null())
        .output()
        .context("Could not launch ffmpeg to save the clip")?;
    if !output.status.success() {
        bail!("Saving the clip failed: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    let concat_took = t_concat.elapsed();
    if let Ok(mut log) = fs::OpenOptions::new().create(true).append(true).open(dir.join("save.log")) {
        let _ = writeln!(
            log,
            "{}: {} segments, waited {} ms for segment, ffmpeg {} ms, total {} ms",
            out_path.display(),
            chosen.len(),
            waited.as_millis(),
            concat_took.as_millis(),
            t0.elapsed().as_millis(),
        );
    }

    if let Some(end) = new_end {
        if let Some(rec) = RECORDER.lock().unwrap().as_mut() {
            if rec.started == started {
                rec.last_saved_end = Some(rec.last_saved_end.map_or(end, |prev| prev.max(end)));
            }
        }
    }

    Ok(path_str(&out_path))
}

/// Stops recording. Safe to call when nothing is running.
pub fn stop_buffer() -> Result<()> {
    let taken = RECORDER.lock().unwrap().take();
    let Some(mut rec) = taken else { return Ok(()) };

    // The audio capture (rec._audio) is dropped when `rec` goes out of scope,
    // i.e. after ffmpeg has exited and closed its sockets, so no audio thread
    // is left blocked writing to it.
    if let Some(stdin) = rec.child.stdin.as_mut() {
        let _ = stdin.write_all(b"q");
        let _ = stdin.flush();
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while rec.child.try_wait()?.is_none() {
        if Instant::now() > deadline {
            let _ = rec.child.kill();
            let _ = rec.child.wait();
            break;
        }
        sleep(Duration::from_millis(50));
    }
    Ok(())
}

#[flutter_rust_bridge::frb(sync)]
pub fn is_buffering() -> bool {
    RECORDER.lock().unwrap().is_some()
}

// ---- helpers ---------------------------------------------------------------

fn read_segment_list(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// End time of a `segments.csv` row (`name,start,end`), in seconds.
fn segment_end(line: &str) -> Option<f64> {
    line.rsplit(',').next()?.trim().parse().ok()
}

/// Deletes only files Clipper made, never anything else in the folder.
fn clear_buffer_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if matches!(path.extension().and_then(|e| e.to_str()), Some("ts" | "csv" | "txt")) {
            let _ = fs::remove_file(path);
        }
    }
}

fn path_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
