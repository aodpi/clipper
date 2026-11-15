#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    io,
    path::Path,
    process::{Child, Command},
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) fn ffmpeg_command(ffmpeg: &Path) -> Command {
    let mut cmd = Command::new(ffmpeg);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Spawns `cmd` and ties the child's lifetime to the app process: if the app
/// exits for any reason (normal close, crash, killed from Task Manager), the
/// OS terminates the child too.
pub(crate) fn spawn_tied(cmd: &mut Command) -> io::Result<Child> {
    let child = cmd.spawn()?;
    #[cfg(windows)]
    job::assign(&child);
    Ok(child)
}

#[cfg(windows)]
mod job {
    use std::{os::windows::io::AsRawHandle, process::Child, sync::OnceLock};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    /// One job for the whole app. Its handle is never closed explicitly; the OS
    /// closes it when the app process ends, which kills everything in the job.
    /// Stored as usize because raw HANDLEs are not Send/Sync.
    static JOB: OnceLock<Option<usize>> = OnceLock::new();

    fn job_handle() -> Option<usize> {
        *JOB.get_or_init(|| unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                return None;
            }
            Some(job as usize)
        })
    }

    pub(super) fn assign(child: &Child) {
        // Best effort: if this fails, the child just runs untied, as before.
        if let Some(job) = job_handle() {
            unsafe {
                AssignProcessToJobObject(job as _, child.as_raw_handle() as _);
            }
        }
    }
}
