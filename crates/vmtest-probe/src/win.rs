use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{HINSTANCE, HMODULE, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIFactory1,
    IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, HIGH_PRIORITY_CLASS, SetPriorityClass, SetThreadPriority,
    THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
    SetWindowsHookExW, TranslateMessage, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};
use windows_core::{Interface, Result};

static FREQ: AtomicI64 = AtomicI64::new(1);

fn qpc_us(count: i64) -> i64 {
    (count as i128 * 1_000_000 / FREQ.load(Ordering::Relaxed) as i128) as i64
}

fn now_us() -> i64 {
    let mut c = 0;
    unsafe {
        let _ = QueryPerformanceCounter(&mut c);
    }
    qpc_us(c)
}

static EVENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn event(t: i64, kind: &str, detail: &str) {
    EVENTS.lock().unwrap().push(format!("{t}\t{kind}\t{detail}"));
}

#[derive(Clone, Copy)]
struct Band {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// State shared between the command loop and the capture thread.
struct Rec {
    band: Option<Band>,
    recording: bool,
    /// Set by `start`; the capture thread answers with state 0 from the last frame.
    want_baseline: bool,
    /// Distinct band images seen since `start`, as (hash, BGRA pixels).
    states: Vec<(u64, Vec<u8>)>,
    last: Option<usize>,
    frames: u64,
    method: String,
    desktop: (u32, u32),
}

static REC: Mutex<Rec> = Mutex::new(Rec {
    band: None,
    recording: false,
    want_baseline: false,
    states: Vec::new(),
    last: None,
    frames: 0,
    method: String::new(),
    desktop: (0, 0),
});

const MAX_STATES: usize = 200;

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

unsafe extern "system" fn key_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let t = now_us();
        let k = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let injected = k.flags.0 & LLKHF_INJECTED.0 != 0;
        event(
            t,
            "key",
            &format!(
                "{}\t{}\t{}\t{:#x}",
                k.vkCode,
                if down { "down" } else { "up" },
                if injected { "inj" } else { "hw" },
                k.dwExtraInfo
            ),
        );
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn hook_thread() {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let module = GetModuleHandleW(None).unwrap_or_default();
        if let Err(e) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), Some(HINSTANCE(module.0)), 0) {
            event(now_us(), "error", &format!("hook: {e}"));
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

struct Dup {
    ctx: ID3D11DeviceContext,
    dup: IDXGIOutputDuplication,
    staging: ID3D11Texture2D,
    width: u32,
    height: u32,
    _device: ID3D11Device,
}

fn open_duplication() -> Result<Dup> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut last_err = None;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(output) = adapter.EnumOutputs(0) else { continue };
            let mut device = None;
            let mut ctx = None;
            if let Err(e) = D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            ) {
                last_err = Some(e);
                continue;
            }
            let (Some(device), Some(ctx)) = (device, ctx) else { continue };
            let output: IDXGIOutput1 = output.cast()?;
            let dup = match output.DuplicateOutput(&device) {
                Ok(d) => d,
                Err(e) => {
                    last_err = Some(e);
                    continue;
                }
            };
            let desc = dup.GetDesc();
            let (width, height) = (desc.ModeDesc.Width, desc.ModeDesc.Height);
            let staging_desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut staging = None;
            device.CreateTexture2D(&staging_desc, None, Some(&mut staging))?;
            return Ok(Dup { ctx, dup, staging: staging.unwrap(), width, height, _device: device });
        }
        Err(last_err.unwrap_or_else(|| windows_core::Error::from_hresult(windows_core::HRESULT(-1))))
    }
}

/// Copies the band out of the staging texture (the last full frame).
fn read_band(d: &Dup, band: Band) -> Result<Vec<u8>> {
    let band = Band {
        x: band.x.min(d.width - 1),
        y: band.y.min(d.height - 1),
        w: band.w.min(d.width - band.x.min(d.width - 1)),
        h: band.h.min(d.height - band.y.min(d.height - 1)),
    };
    let mut out = Vec::with_capacity((band.w * band.h * 4) as usize);
    unsafe {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        d.ctx.Map(&d.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        for row in band.y..band.y + band.h {
            let start = mapped.pData.cast::<u8>().add((row * mapped.RowPitch + band.x * 4) as usize);
            out.extend_from_slice(std::slice::from_raw_parts(start, (band.w * 4) as usize));
        }
        d.ctx.Unmap(&d.staging, 0);
    }
    Ok(out)
}

fn capture_thread() {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    }
    loop {
        let d = match open_duplication() {
            Ok(d) => d,
            Err(e) => {
                REC.lock().unwrap().method = format!("none ({e})");
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
        };
        {
            let mut rec = REC.lock().unwrap();
            rec.method = "dxgi".into();
            rec.desktop = (d.width, d.height);
        }
        if let Err(e) = run_duplication(&d) {
            event(now_us(), "capture-restart", &format!("{e}"));
        }
    }
}

fn run_duplication(d: &Dup) -> Result<()> {
    loop {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        let present = match unsafe { d.dup.AcquireNextFrame(8, &mut info, &mut resource) } {
            Ok(()) => {
                let fresh = info.LastPresentTime != 0;
                if fresh {
                    let tex: ID3D11Texture2D = resource.as_ref().unwrap().cast()?;
                    unsafe { d.ctx.CopyResource(&d.staging, &tex) };
                }
                // Read the band before releasing the frame, so the copy is complete.
                let result = if fresh { on_frame(d, qpc_us(info.LastPresentTime)) } else { Ok(()) };
                unsafe { d.dup.ReleaseFrame()? };
                result?;
                fresh
            }
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => false,
            Err(e) => return Err(e),
        };
        if !present {
            let mut rec = REC.lock().unwrap();
            if rec.want_baseline {
                take_baseline(d, &mut rec)?;
            }
        }
    }
}

fn take_baseline(d: &Dup, rec: &mut Rec) -> Result<()> {
    rec.want_baseline = false;
    rec.states.clear();
    rec.last = None;
    if let Some(band) = rec.band {
        let pixels = read_band(d, band)?;
        rec.states.push((fnv(&pixels), pixels));
        rec.last = Some(0);
        event(now_us(), "baseline", "0");
    }
    Ok(())
}

fn on_frame(d: &Dup, present_us: i64) -> Result<()> {
    let mut rec = REC.lock().unwrap();
    rec.frames += 1;
    if rec.want_baseline {
        return take_baseline(d, &mut rec);
    }
    let (true, Some(band)) = (rec.recording, rec.band) else { return Ok(()) };
    let pixels = read_band(d, band)?;
    let hash = fnv(&pixels);
    let id = match rec.states.iter().position(|(h, _)| *h == hash) {
        Some(i) => i,
        None if rec.states.len() < MAX_STATES => {
            rec.states.push((hash, pixels));
            rec.states.len() - 1
        }
        None => usize::MAX,
    };
    if rec.last == Some(id) {
        event(present_us, "same", "");
    } else {
        rec.last = Some(id);
        event(present_us, "frame", &id.to_string());
    }
    Ok(())
}

fn write_bmp(path: &Path, w: u32, h: u32, bgra: &[u8]) -> std::io::Result<()> {
    let mut out = Vec::with_capacity(54 + bgra.len());
    let size = 54 + bgra.len() as u32;
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(-(h as i32)).to_le_bytes()); // top-down
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    out.extend_from_slice(bgra);
    fs::write(path, out)
}

fn run_command(dir: &Path, cmd: &str) -> String {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    match parts.as_slice() {
        ["band", x, y, w, h] => {
            let parse = |s: &str| s.parse::<u32>().unwrap_or(0);
            REC.lock().unwrap().band = Some(Band { x: parse(x), y: parse(y), w: parse(w).max(1), h: parse(h).max(1) });
            "ok".into()
        }
        ["start"] => {
            EVENTS.lock().unwrap().clear();
            {
                let mut rec = REC.lock().unwrap();
                rec.recording = true;
                rec.want_baseline = true;
            }
            // The capture thread takes state 0 within one acquire timeout.
            for _ in 0..100 {
                if !REC.lock().unwrap().want_baseline {
                    event(now_us(), "start", "");
                    return "ok".into();
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            "error: no baseline".into()
        }
        ["dump", name] => {
            let (states, band) = {
                let mut rec = REC.lock().unwrap();
                rec.recording = false;
                (std::mem::take(&mut rec.states), rec.band)
            };
            let events = std::mem::take(&mut *EVENTS.lock().unwrap());
            let mut text = String::from("t_us\tkind\tdetail\n");
            for e in &events {
                text.push_str(e);
                text.push('\n');
            }
            if let Err(e) = fs::write(dir.join(format!("{name}.tsv")), text) {
                return format!("error: {e}");
            }
            if let Some(b) = band {
                let (w, h) = clamp_size(b);
                for (i, (_, px)) in states.iter().enumerate() {
                    let ph = (px.len() as u32 / 4) / w.max(1);
                    let _ = write_bmp(&dir.join(format!("{name}-{i}.bmp")), w, ph.min(h), px);
                }
            }
            format!("ok {} events {} states", events.len(), states.len())
        }
        ["bbox"] => {
            let rec = REC.lock().unwrap();
            let (Some(b), Some(last)) = (rec.band, rec.last) else { return "none".into() };
            let (w, _) = clamp_size(b);
            let (a, z) = (&rec.states[0].1, &rec.states[last].1);
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
            for (i, (p, q)) in a.chunks(4).zip(z.chunks(4)).enumerate() {
                if p != q {
                    let (x, y) = (i as u32 % w, i as u32 / w);
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
            if x0 == u32::MAX { "none".into() } else { format!("{} {} {} {}", b.x + x0, b.y + y0, x1 - x0 + 1, y1 - y0 + 1) }
        }
        ["info"] => {
            let rec = REC.lock().unwrap();
            format!("{} frames {} desktop {}x{}", rec.method, rec.frames, rec.desktop.0, rec.desktop.1)
        }
        ["quit"] => std::process::exit(0),
        _ => format!("error: unknown command {cmd:?}"),
    }
}

/// The band as read_band clamps it to the desktop.
fn clamp_size(b: Band) -> (u32, u32) {
    let (dw, dh) = REC.try_lock().map(|r| r.desktop).unwrap_or((0, 0));
    if dw == 0 {
        return (b.w, b.h);
    }
    let x = b.x.min(dw - 1);
    let y = b.y.min(dh - 1);
    (b.w.min(dw - x), b.h.min(dh - y))
}

pub fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| r"C:\t\probe".into()));
    let _ = fs::create_dir_all(&dir);
    unsafe {
        let mut f = 0;
        let _ = QueryPerformanceFrequency(&mut f);
        FREQ.store(f.max(1), Ordering::Relaxed);
        let _ = SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
    }
    std::thread::spawn(hook_thread);
    std::thread::spawn(capture_thread);
    let cmd_path = dir.join("cmd.txt");
    let mut last_ack: Option<PathBuf> = None;
    loop {
        if let Ok(text) = fs::read_to_string(&cmd_path) {
            // The guest agent creates the file before it writes to it: a
            // read in between finds it empty. Wait for "<seq> <command>".
            if !text.trim().contains(' ') {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            let _ = fs::remove_file(&cmd_path);
            // The host has read the previous answer before sending this command.
            if let Some(old) = last_ack.take() {
                let _ = fs::remove_file(old);
            }
            let text = text.trim();
            let (seq, cmd) = text.split_once(' ').unwrap_or((text, ""));
            let result = run_command(&dir, cmd);
            // One answer file per command: the host may still hold an older one open.
            let tmp = dir.join(format!("ack-{seq}.tmp"));
            let ack = dir.join(format!("ack-{seq}.txt"));
            if fs::write(&tmp, &result).is_ok() && fs::rename(&tmp, &ack).is_ok() {
                last_ack = Some(ack);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
