use anyhow::Result;

/// Puts the file on the clipboard the same way Explorer's "Copy" does, so it
/// can be pasted into Explorer, Discord, chat apps, etc.
pub fn copy_file_to_clipboard(path: String) -> Result<()> {
    imp::copy_file(&path)
}

#[cfg(windows)]
mod imp {
    use anyhow::{bail, Result};
    use std::{mem::size_of, ptr};
    use windows_sys::Win32::{
        Foundation::{GlobalFree, POINT},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
            Ole::CF_HDROP,
        },
        UI::Shell::DROPFILES,
    };

    pub(super) fn copy_file(path: &str) -> Result<()> {
        let absolute = std::path::absolute(path)?;
        // DROPFILES is followed by a double-NUL-terminated list of UTF-16 paths.
        let mut wide: Vec<u16> = absolute.as_os_str().to_string_lossy().encode_utf16().collect();
        wide.extend([0, 0]);

        let header = size_of::<DROPFILES>();
        let bytes = header + wide.len() * size_of::<u16>();

        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if mem.is_null() {
                bail!("Could not allocate clipboard memory");
            }
            let base = GlobalLock(mem) as *mut u8;
            if base.is_null() {
                GlobalFree(mem);
                bail!("Could not lock clipboard memory");
            }
            ptr::write(
                base as *mut DROPFILES,
                DROPFILES { pFiles: header as u32, pt: POINT { x: 0, y: 0 }, fNC: 0, fWide: 1 },
            );
            ptr::copy_nonoverlapping(wide.as_ptr(), base.add(header) as *mut u16, wide.len());
            GlobalUnlock(mem);

            if OpenClipboard(ptr::null_mut()) == 0 {
                GlobalFree(mem);
                bail!("The clipboard is busy. Try again.");
            }
            EmptyClipboard();
            let ok = !SetClipboardData(CF_HDROP as u32, mem).is_null();
            CloseClipboard();
            if !ok {
                // Ownership only passes to the clipboard on success.
                GlobalFree(mem);
                bail!("Could not put the file on the clipboard");
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub(super) fn copy_file(_path: &str) -> anyhow::Result<()> {
        anyhow::bail!("Copying files to the clipboard is only supported on Windows")
    }
}
