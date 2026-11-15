use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::api::ffmpeg_command::{ffmpeg_command, spawn_tied};

/// Cuts `[start_ms, end_ms)` out of `clip_path` into a new file next to it and
/// returns the new path. The original clip is left untouched.
///
/// The video is re-encoded so the cut lands on the exact frame instead of the
/// nearest keyframe.
pub fn trim_clip(ffmpeg_path: String, clip_path: String, start_ms: u32, end_ms: u32) -> Result<String> {
    if end_ms <= start_ms {
        bail!("The end of the trim must be after the start");
    }

    let source = PathBuf::from(&clip_path);
    let dir = source.parent().context("The clip has no parent folder")?;
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "clip".into());
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let out = dir.join(format!("{stem}_trim_{stamp}.mp4"));
    // Write to a temp name and rename, so nothing ever sees a half-written clip.
    let temp = out.with_extension("part.mp4");

    let child = spawn_tied(
        ffmpeg_command(Path::new(&ffmpeg_path))
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(["-ss", &seconds(start_ms), "-i"])
            .arg(&source)
            .args(["-t", &seconds(end_ms - start_ms)])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p"])
            .args(["-c:a", "aac", "-b:a", "160k"])
            .args(["-movflags", "+faststart"])
            .arg(&temp)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped()),
    )
    .context("Could not launch ffmpeg")?;
    let output = child.wait_with_output()?;
    if !output.status.success() || !temp.exists() {
        let _ = fs::remove_file(&temp);
        bail!("Trimming failed: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    fs::rename(&temp, &out)?;
    Ok(out.to_string_lossy().into_owned())
}

fn seconds(ms: u32) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}
