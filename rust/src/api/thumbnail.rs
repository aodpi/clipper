use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub fn create_thumbnail(ffmpeg_path: String, clip_path: String, thumb_path: String) -> Result<String> {
    let thumb = PathBuf::from(&thumb_path);
    if thumb.exists() {
        return Ok(thumb_path);
    }
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    if thumb.exists() {
        return Ok(thumb_path); // made while we were waiting
    }
    if let Some(dir) = thumb.parent() {
        fs::create_dir_all(dir).context("Could not create the thumbnails folder")?;
    }

    // Write to a temp name and rename, so the UI never loads a half-written file.
    let temp = thumb.with_extension("part.jpg");
    let child = ffmpeg_command(Path::new(&ffmpeg_path))
        .args(["-hide_banner", "-loglevel", "error", "-y", "-sseof", "-2", "-i"])
        .arg(&clip_path)
        .args(["-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "5", "-update", "1"])
        .arg(&temp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("Could not launch ffmpeg")?;
    let output = child.wait_with_output()?;
    if !output.status.success() || !temp.exists() {
        let _ = fs::remove_file(&temp);
        bail!("Thumbnail failed: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    fs::rename(&temp, &thumb)?;
    Ok(thumb_path)
}

fn ffmpeg_command(ffmpeg: &Path) -> Command {
    let mut cmd = Command::new(ffmpeg);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    cmd
}
