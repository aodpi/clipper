//! Per-application audio capture (WASAPI process loopback, Windows 10 2004+).
//!
//! Used to split "game audio" from "everything else": a [`GameTracker`] keeps
//! the process id of the last app that filled its monitor while in front (the
//! game), and a [`ProcessCapture`] records either that app's process tree only
//! or everything except it. When the game changes, the capture is re-opened
//! for the new process; the writer pads the short gap with silence.

use anyhow::{anyhow, Context, Result};
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::core::{implement, Interface, Ref, HRESULT, IUnknown};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::{
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, BLOB, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;

/// Process loopback has no mix format of its own; we ask for this one and
/// Windows converts.
pub(crate) const RATE: u32 = 48_000;
pub(crate) const CHANNELS: u16 = 2;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const GAME_POLL: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Only the game's process tree.
    GameOnly,
    /// Everything except the game's process tree.
    AllButGame,
}

// ---- game detection --------------------------------------------------------

/// Watches the foreground window and remembers the last app that covered its
/// whole monitor (fullscreen or borderless): that is taken to be the game.
/// It stays the game until another fullscreen app comes to the front, so
/// alt-tabbing to a voice chat app doesn't change it.
pub(crate) struct GameTracker {
    pid: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl GameTracker {
    /// `log`: file to append "game is now ..." lines to.
    pub(crate) fn start(log: PathBuf) -> Self {
        let pid = Arc::new(AtomicU32::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (p, s) = (pid.clone(), stop.clone());
        let thread = thread::Builder::new()
            .name("clipper-game-tracker".into())
            .spawn(move || {
                while !s.load(Ordering::Relaxed) {
                    if let Some(found) = fullscreen_foreground_pid() {
                        if p.swap(found, Ordering::Relaxed) != found {
                            if let Ok(mut f) = OpenOptions::new().append(true).open(&log) {
                                let name = process_name(found).unwrap_or_else(|| "?".into());
                                let _ = writeln!(f, "audio: game is now {name} (pid {found})");
                            }
                        }
                    }
                    // Sleep in short steps so stopping is quick.
                    for _ in 0..(GAME_POLL.as_millis() / 50) {
                        if s.load(Ordering::Relaxed) {
                            return;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            })
            .ok();
        Self { pid, stop, thread }
    }

    pub(crate) fn pid(&self) -> Arc<AtomicU32> {
        self.pid.clone()
    }
}

impl Drop for GameTracker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn fullscreen_foreground_pid() -> Option<u32> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }

        // The desktop and taskbar also cover the screen; they're not games.
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..len.max(0) as usize]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return None;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }

        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
        if monitor.is_null() {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let m = info.rcMonitor;
        let covers = rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom;
        covers.then_some(pid)
    }
}

fn process_name(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(handle);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Some(path.rsplit('\\').next().unwrap_or(&path).to_string())
    }
}

// ---- capture ---------------------------------------------------------------

/// Captures the game's audio (or everything but it) into `queue` as
/// interleaved f32 stereo at [`RATE`]. Stops when dropped.
pub(crate) struct ProcessCapture {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ProcessCapture {
    /// Fails if process loopback isn't available (older Windows).
    pub(crate) fn start(
        mode: Mode,
        game: Arc<AtomicU32>,
        queue: Arc<Mutex<VecDeque<f32>>>,
    ) -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();
        let thread = thread::Builder::new()
            .name("clipper-process-loopback".into())
            .spawn(move || unsafe { run(mode, &game, &queue, &stop_flag, ready_tx) })
            .context("Could not start the audio thread")?;
        ready_rx
            .recv()
            .map_err(|_| anyhow!("The audio thread exited unexpectedly"))??;
        Ok(Self { stop, thread: Some(thread) })
    }
}

impl Drop for ProcessCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Stream {
    client: IAudioClient,
    capture: IAudioCaptureClient,
}

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

unsafe fn run(
    mode: Mode,
    game: &AtomicU32,
    queue: &Mutex<VecDeque<f32>>,
    stop: &AtomicBool,
    ready: mpsc::Sender<Result<()>>,
) {
    let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
    let event = match CreateEventW(None, false, false, None) {
        Ok(e) => e,
        Err(e) => {
            let _ = ready.send(Err(anyhow!(e).context("Could not create an audio event")));
            return;
        }
    };

    let own = std::process::id();
    let mut ready = Some(ready);
    let mut stream: Option<Stream> = None;
    let mut target = u32::MAX;

    while !stop.load(Ordering::Relaxed) {
        let g = game.load(Ordering::Relaxed);
        // No game yet: "all but game" leaves out only Clipper itself (e.g. a
        // clip being previewed); "game only" opens a stream just to check
        // that capture works, then records silence.
        let want = if g == 0 { own } else { g };
        if want != target {
            target = want;
            stream = None;
            match open(want, mode, event) {
                Ok(s) => {
                    if let Some(r) = ready.take() {
                        let _ = r.send(Ok(()));
                    }
                    if !(mode == Mode::GameOnly && g == 0) {
                        stream = Some(s);
                    }
                }
                Err(e) => {
                    if let Some(r) = ready.take() {
                        let _ = r.send(Err(e));
                        break;
                    }
                    // A later switch failed: record silence until the next one.
                }
            }
        }

        match &stream {
            Some(s) => {
                WaitForSingleObject(event, 50);
                if drain(&s.capture, queue).is_err() {
                    stream = None; // e.g. the process went away
                }
            }
            None => thread::sleep(Duration::from_millis(50)),
        }
    }

    drop(stream);
    let _ = CloseHandle(event);
    if com {
        CoUninitialize();
    }
}

unsafe fn drain(capture: &IAudioCaptureClient, queue: &Mutex<VecDeque<f32>>) -> windows::core::Result<()> {
    loop {
        if capture.GetNextPacketSize()? == 0 {
            return Ok(());
        }
        let mut data = std::ptr::null_mut();
        let mut frames = 0u32;
        let mut flags = 0u32;
        capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
        let samples = frames as usize * usize::from(CHANNELS);
        {
            let mut q = queue.lock().unwrap();
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                q.extend(std::iter::repeat_n(0.0f32, samples));
            } else {
                q.extend(std::slice::from_raw_parts(data as *const f32, samples).iter().copied());
            }
        }
        capture.ReleaseBuffer(frames)?;
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Activated(Mutex<mpsc::Sender<()>>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
    fn ActivateCompleted(
        &self,
        _op: Ref<IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        let _ = self.0.lock().unwrap().send(());
        Ok(())
    }
}

unsafe fn open(pid: u32, mode: Mode, event: HANDLE) -> Result<Stream> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: match mode {
                    Mode::GameOnly => PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                    Mode::AllButGame => PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
                },
            },
        },
    };
    // ManuallyDrop: PROPVARIANT's Drop calls PropVariantClear, which would
    // try to free the blob, but it points at `params` on our stack.
    let prop = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                        pBlobData: &mut params as *mut _ as *mut u8,
                    },
                },
            }),
        },
    });

    let (tx, rx) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Activated(Mutex::new(tx)).into();
    let op = ActivateAudioInterfaceAsync(
        VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        &IAudioClient::IID,
        Some(&*prop as *const PROPVARIANT),
        &handler,
    )
    .context("Per-app audio capture is not available (needs Windows 10 2004 or newer)")?;
    rx.recv_timeout(Duration::from_secs(5))
        .map_err(|_| anyhow!("Timed out opening per-app audio capture"))?;

    let mut hr = HRESULT(0);
    let mut iface: Option<IUnknown> = None;
    op.GetActivateResult(&mut hr, &mut iface)?;
    hr.ok().context("Could not open per-app audio capture")?;
    let client: IAudioClient = iface
        .ok_or_else(|| anyhow!("Per-app audio capture returned no client"))?
        .cast()?;

    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT,
        nChannels: CHANNELS,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * u32::from(CHANNELS) * 4,
        nBlockAlign: CHANNELS * 4,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    client
        .Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK
                | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
            2_000_000, // 200 ms buffer
            0,
            &format,
            None,
        )
        .context("Could not set up per-app audio capture")?;
    client.SetEventHandle(event)?;
    let capture: IAudioCaptureClient = client.GetService()?;
    client.Start()?;
    Ok(Stream { client, capture })
}
