use anyhow::{bail, Context, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// Length of an mp4 clip in milliseconds, read from its `moov/mvhd` header.
/// Only reads a few bytes, so it's cheap enough to call for every clip card.
pub fn clip_duration_ms(clip_path: String) -> Result<u32> {
    let mut file = File::open(&clip_path).context("Could not open the clip")?;
    let file_len = file.metadata()?.len();

    let (moov_start, moov_end) =
        find_box(&mut file, 0, file_len, b"moov")?.context("The clip has no moov box")?;
    let (mvhd_start, _) =
        find_box(&mut file, moov_start, moov_end, b"mvhd")?.context("The clip has no mvhd box")?;

    file.seek(SeekFrom::Start(mvhd_start))?;
    let version = read_u8(&mut file)?;
    file.seek(SeekFrom::Current(3))?; // flags
    let (timescale, duration) = if version == 1 {
        file.seek(SeekFrom::Current(16))?; // creation + modification time
        (read_u32(&mut file)?, read_u64(&mut file)?)
    } else {
        file.seek(SeekFrom::Current(8))?;
        (read_u32(&mut file)?, u64::from(read_u32(&mut file)?))
    };
    if timescale == 0 {
        bail!("The clip's timescale is zero");
    }
    let ms = u128::from(duration) * 1000 / u128::from(timescale);
    Ok(u32::try_from(ms).unwrap_or(u32::MAX))
}

/// Finds a box of type `kind` among the boxes in `[start, end)`.
/// Returns where its payload starts and where the box ends.
fn find_box(file: &mut File, start: u64, end: u64, kind: &[u8; 4]) -> Result<Option<(u64, u64)>> {
    let mut pos = start;
    while pos + 8 <= end {
        file.seek(SeekFrom::Start(pos))?;
        let size32 = read_u32(file)?;
        let mut box_type = [0u8; 4];
        file.read_exact(&mut box_type)?;
        let (header, size) = match size32 {
            0 => (8, end - pos), // box runs to the end of its parent
            1 => (16, read_u64(file)?),
            n => (8, u64::from(n)),
        };
        if size < header {
            bail!("The clip has a malformed box");
        }
        if &box_type == kind {
            return Ok(Some((pos + header, (pos + size).min(end))));
        }
        pos += size;
    }
    Ok(None)
}

fn read_u8(file: &mut File) -> Result<u8> {
    let mut b = [0u8; 1];
    file.read_exact(&mut b)?;
    Ok(b[0])
}

fn read_u32(file: &mut File) -> Result<u32> {
    let mut b = [0u8; 4];
    file.read_exact(&mut b)?;
    Ok(u32::from_be_bytes(b))
}

fn read_u64(file: &mut File) -> Result<u64> {
    let mut b = [0u8; 8];
    file.read_exact(&mut b)?;
    Ok(u64::from_be_bytes(b))
}
