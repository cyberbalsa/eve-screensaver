pub mod config_ui;

use anyhow::{Context, Result, bail};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView;
use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, IDXGISwapChain1};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_LEFT, VK_RIGHT, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetCursorPos, IDC_ARROW, LoadCursorW, MB_ICONERROR, MB_OK, MSG, MessageBoxW,
    PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassW, SW_SHOW, SetForegroundWindow,
    SetWindowTextW, ShowCursor, ShowWindow, TranslateMessage, WM_ACTIVATEAPP, WM_CLOSE,
    WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_SIZE, WNDCLASSW,
    WS_CHILD, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use crate::eve::EveInstall;
use crate::gfx::create_swap_chain;
use crate::gfx::renderer::{Renderer, Studio};
use crate::scenes::shots::SHOTS;
use crate::settings::{Settings, resolve_eve_cache_root};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    Screensaver,
    Preview(isize),
    Windowed,
}

static SHOULD_QUIT: AtomicBool = AtomicBool::new(false);
static NEXT_SHOT_REQ: AtomicBool = AtomicBool::new(false);
static PREV_SHOT_REQ: AtomicBool = AtomicBool::new(false);
static TOGGLE_PAUSE_REQ: AtomicBool = AtomicBool::new(false);
static IS_SCREENSAVER_MODE: AtomicBool = AtomicBool::new(false);
static START_MOUSE_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN);
static START_MOUSE_Y: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN);
static GRACE_ACTIVE: AtomicBool = AtomicBool::new(true);

pub fn enable_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn show_error_box(title: &str, message: &str) {
    let t: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let m: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(m.as_ptr()),
            PCWSTR(t.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct MonitorRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn enumerate_monitors() -> Vec<MonitorRect> {
    let mut list: Vec<MonitorRect> = Vec::new();
    unsafe extern "system" fn cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = unsafe { &mut *(data.0 as *mut Vec<MonitorRect>) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(hmon, &mut info).as_bool() } {
            let r = info.rcMonitor;
            list.push(MonitorRect {
                x: r.left,
                y: r.top,
                w: (r.right - r.left).max(64),
                h: (r.bottom - r.top).max(64),
            });
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(cb),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    if list.is_empty() {
        list.push(MonitorRect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        });
    }
    list
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE | WM_DESTROY => {
            SHOULD_QUIT.store(true, Ordering::SeqCst);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if IS_SCREENSAVER_MODE.load(Ordering::Relaxed) {
                SHOULD_QUIT.store(true, Ordering::SeqCst);
            } else if vk == VK_ESCAPE.0 || vk == b'Q' as u16 {
                SHOULD_QUIT.store(true, Ordering::SeqCst);
            } else if vk == VK_RIGHT.0 {
                NEXT_SHOT_REQ.store(true, Ordering::SeqCst);
            } else if vk == VK_LEFT.0 {
                PREV_SHOT_REQ.store(true, Ordering::SeqCst);
            } else if vk == VK_SPACE.0 {
                TOGGLE_PAUSE_REQ.store(true, Ordering::SeqCst);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            if IS_SCREENSAVER_MODE.load(Ordering::Relaxed) && !GRACE_ACTIVE.load(Ordering::Relaxed)
            {
                SHOULD_QUIT.store(true, Ordering::SeqCst);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if IS_SCREENSAVER_MODE.load(Ordering::Relaxed) && !GRACE_ACTIVE.load(Ordering::Relaxed)
            {
                let mut pt = POINT::default();
                if unsafe { GetCursorPos(&mut pt).is_ok() } {
                    let sx = START_MOUSE_X.load(Ordering::Relaxed);
                    let sy = START_MOUSE_Y.load(Ordering::Relaxed);
                    if sx == i32::MIN {
                        START_MOUSE_X.store(pt.x, Ordering::Relaxed);
                        START_MOUSE_Y.store(pt.y, Ordering::Relaxed);
                    } else if (pt.x - sx).abs() > 8 || (pt.y - sy).abs() > 8 {
                        SHOULD_QUIT.store(true, Ordering::SeqCst);
                    }
                }
            }
            LRESULT(0)
        }
        WM_ACTIVATEAPP => {
            if IS_SCREENSAVER_MODE.load(Ordering::Relaxed)
                && !GRACE_ACTIVE.load(Ordering::Relaxed)
                && wparam.0 == 0
            {
                SHOULD_QUIT.store(true, Ordering::SeqCst);
            }
            LRESULT(0)
        }
        WM_SIZE => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

struct ScreenTarget {
    hwnd: HWND,
    swap_chain: IDXGISwapChain1,
    back_rtv: ID3D11RenderTargetView,
    out_w: u32,
    out_h: u32,
    renderer: Renderer,
    playlist: Vec<usize>,
    cursor: usize,
    shot_elapsed: f32,
    dissolve: f32,
    preloaded_for: usize,
    cur_seed: u64,
    next_seed: u64,
}

fn draw_seed(enabled: bool) -> u64 {
    if enabled {
        rand::random::<u64>().max(1)
    } else {
        0
    }
}

fn render_dimensions(out_w: u32, out_h: u32, quality: usize, preview: bool) -> (u32, u32) {
    if preview {
        return (out_w.max(160), out_h.max(90));
    }
    let scale = match quality {
        0 => 0.78f32,
        2 => 1.25f32,
        _ => 1.0f32,
    };
    let rw = ((out_w as f32 * scale).round() as u32).clamp(640, 3840);
    let rh = ((out_h as f32 * scale).round() as u32).clamp(360, 2160);
    (rw, rh)
}

pub fn run(
    settings: &Settings,
    mode: RunMode,
    override_order: Option<Vec<usize>>,
    seed_override: Option<u64>,
) -> Result<()> {
    enable_dpi_awareness();

    let Some(eve_root) = resolve_eve_cache_root(Path::new(&settings.eve_path)) else {
        bail!(
            "Could not find a valid EVE Online installation at '{}'.\n\
             Open EVE Screensaver Settings (/c) and select your EVE Online folder (the folder containing ResFiles and tq).",
            settings.eve_path
        );
    };
    let install = Arc::new(EveInstall::open(&eve_root)?);
    let studio = Studio::new(install)?;

    SHOULD_QUIT.store(false, Ordering::SeqCst);
    NEXT_SHOT_REQ.store(false, Ordering::SeqCst);
    PREV_SHOT_REQ.store(false, Ordering::SeqCst);
    TOGGLE_PAUSE_REQ.store(false, Ordering::SeqCst);
    IS_SCREENSAVER_MODE.store(mode == RunMode::Screensaver, Ordering::SeqCst);
    START_MOUSE_X.store(i32::MIN, Ordering::SeqCst);
    START_MOUSE_Y.store(i32::MIN, Ordering::SeqCst);
    GRACE_ACTIVE.store(true, Ordering::SeqCst);

    let hinst = unsafe { GetModuleHandleW(None)? };
    let cls_name = w!("EveScreensaverWindowClass");
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinst.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: cls_name,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let base_order = override_order
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| settings.order());

    let duration_secs = settings.length.max(10) as f32;
    let randomize_enabled = settings.randomize && seed_override != Some(0);
    let mut targets: Vec<ScreenTarget> = Vec::new();
    match mode {
        RunMode::Screensaver => {
            let monitors = enumerate_monitors();
            let mon_count = monitors.len().max(1);
            for (idx, m) in monitors.iter().enumerate() {
                let hwnd = unsafe {
                    CreateWindowExW(
                        WS_EX_TOPMOST,
                        cls_name,
                        w!("EVE Screensaver"),
                        WS_POPUP | WS_VISIBLE,
                        m.x,
                        m.y,
                        m.w,
                        m.h,
                        None,
                        None,
                        hinst,
                        None,
                    )?
                };
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    if idx == 0 {
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
                let (sc, rtv) = create_swap_chain(&studio.device, hwnd, m.w as u32, m.h as u32)?;
                let (rw, rh) = render_dimensions(m.w as u32, m.h as u32, settings.quality, false);
                let renderer = Renderer::new(&studio, rw, rh, settings.quality >= 1)?;
                let mut pl = base_order.clone();
                let mut initial_elapsed = 0.0f32;
                if settings.independent && idx > 0 && pl.len() > 1 {
                    // Guarantee every monitor gets a distinct scene + staggered transition timing
                    let stride = (pl.len() / mon_count).max(1);
                    let rot = (idx * stride) % pl.len();
                    pl.rotate_left(rot);
                    initial_elapsed = ((idx as f32 * duration_secs * 0.37) % (duration_secs * 0.85)).max(0.0);
                }
                targets.push(ScreenTarget {
                    hwnd,
                    swap_chain: sc,
                    back_rtv: rtv,
                    out_w: m.w as u32,
                    out_h: m.h as u32,
                    renderer,
                    playlist: pl,
                    cursor: 0,
                    shot_elapsed: initial_elapsed,
                    dissolve: 0.0,
                    preloaded_for: usize::MAX,
                    cur_seed: seed_override.unwrap_or_else(|| draw_seed(randomize_enabled)),
                    next_seed: draw_seed(randomize_enabled),
                });
            }
            unsafe {
                ShowCursor(false);
            }
        }
        RunMode::Preview(parent_raw) => {
            let parent = HWND(parent_raw as *mut _);
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(parent, &mut rc);
            }
            let pw = (rc.right - rc.left).max(160) as u32;
            let ph = (rc.bottom - rc.top).max(90) as u32;
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    cls_name,
                    w!("EVE Screensaver Preview"),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    pw as i32,
                    ph as i32,
                    parent,
                    None,
                    hinst,
                    None,
                )?
            };
            let (sc, rtv) = create_swap_chain(&studio.device, hwnd, pw, ph)?;
            let (rw, rh) = render_dimensions(pw, ph, 0, true);
            let renderer = Renderer::new(&studio, rw, rh, false)?;
            targets.push(ScreenTarget {
                hwnd,
                swap_chain: sc,
                back_rtv: rtv,
                out_w: pw,
                out_h: ph,
                renderer,
                playlist: base_order,
                cursor: 0,
                shot_elapsed: 0.0,
                dissolve: 0.0,
                preloaded_for: usize::MAX,
                cur_seed: seed_override.unwrap_or_else(|| draw_seed(randomize_enabled)),
                next_seed: draw_seed(randomize_enabled),
            });
        }
        RunMode::Windowed => {
            let ww = 1280u32;
            let wh = 720u32;
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    cls_name,
                    w!("EVE Screensaver"),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    120,
                    80,
                    ww as i32,
                    wh as i32,
                    None,
                    None,
                    hinst,
                    None,
                )?
            };
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut rc);
            }
            let cw = (rc.right - rc.left).max(320) as u32;
            let ch = (rc.bottom - rc.top).max(180) as u32;
            let (sc, rtv) = create_swap_chain(&studio.device, hwnd, cw, ch)?;
            let (rw, rh) = render_dimensions(cw, ch, settings.quality, false);
            let renderer = Renderer::new(&studio, rw, rh, settings.quality >= 1)?;
            targets.push(ScreenTarget {
                hwnd,
                swap_chain: sc,
                back_rtv: rtv,
                out_w: cw,
                out_h: ch,
                renderer,
                playlist: base_order,
                cursor: 0,
                shot_elapsed: 0.0,
                dissolve: 0.0,
                preloaded_for: usize::MAX,
                cur_seed: seed_override.unwrap_or_else(|| draw_seed(randomize_enabled)),
                next_seed: draw_seed(randomize_enabled),
            });
        }
    }

    let dissolve_secs = 1.8f32;
    let target_fps = match mode {
        RunMode::Preview(_) => 30,
        _ => settings.rate,
    };
    let frame_budget = if target_fps > 0 {
        Some(Duration::from_secs_f64(1.0 / target_fps as f64))
    } else {
        None
    };

    let start_instant = Instant::now();
    let mut last_tick = Instant::now();
    let mut paused = false;
    let mut fade_in = 0.0f32;

    if mode == RunMode::Windowed {
        if let Some(t) = targets.first() {
            let s = &SHOTS[t.playlist[t.cursor] % SHOTS.len()];
            let title = wide(&format!(
                "EVE Screensaver — {} ({})  [←/→ Scene · Space Pause · Esc Exit]",
                s.name, s.region
            ));
            unsafe {
                let _ = SetWindowTextW(t.hwnd, PCWSTR(title.as_ptr()));
            }
        }
    }

    let mut msg = MSG::default();
    while !SHOULD_QUIT.load(Ordering::Relaxed) {
        while unsafe { PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() } {
            if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                SHOULD_QUIT.store(true, Ordering::SeqCst);
                break;
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if SHOULD_QUIT.load(Ordering::Relaxed) {
            break;
        }

        if GRACE_ACTIVE.load(Ordering::Relaxed) && start_instant.elapsed() > Duration::from_millis(450)
        {
            GRACE_ACTIVE.store(false, Ordering::SeqCst);
        }

        let now = Instant::now();
        let raw_dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.1);
        last_tick = now;
        fade_in = (fade_in + raw_dt * 1.4).min(1.0);

        if TOGGLE_PAUSE_REQ.swap(false, Ordering::SeqCst) {
            paused = !paused;
        }
        let step_next = NEXT_SHOT_REQ.swap(false, Ordering::SeqCst);
        let step_prev = PREV_SHOT_REQ.swap(false, Ordering::SeqCst);

        let dt = if paused { 0.0 } else { raw_dt };

        let mut should_reclaim = false;
        for target in &mut targets {
            let mut changed_shot = false;
            if step_next {
                target.renderer.swap_buffers();
                target.cursor = (target.cursor + 1) % target.playlist.len();
                target.shot_elapsed = 0.0;
                target.dissolve = 1.0;
                target.cur_seed = draw_seed(randomize_enabled);
                target.next_seed = draw_seed(randomize_enabled);
                target.preloaded_for = usize::MAX;
                changed_shot = true;
            } else if step_prev {
                target.renderer.swap_buffers();
                target.cursor = (target.cursor + target.playlist.len() - 1) % target.playlist.len();
                target.shot_elapsed = 0.0;
                target.dissolve = 1.0;
                target.cur_seed = draw_seed(randomize_enabled);
                target.next_seed = draw_seed(randomize_enabled);
                target.preloaded_for = usize::MAX;
                changed_shot = true;
            } else {
                target.shot_elapsed += dt;
                if target.shot_elapsed >= duration_secs {
                    target.renderer.swap_buffers();
                    target.cursor = (target.cursor + 1) % target.playlist.len();
                    target.shot_elapsed = 0.0;
                    target.dissolve = 1.0;
                    target.cur_seed = target.next_seed;
                    target.next_seed = draw_seed(randomize_enabled);
                    target.preloaded_for = usize::MAX;
                    changed_shot = true;
                }
            }

            let cur_idx = target.playlist[target.cursor] % SHOTS.len();
            let next_idx = target.playlist[(target.cursor + 1) % target.playlist.len()] % SHOTS.len();

            if changed_shot && mode == RunMode::Windowed {
                let s = &SHOTS[cur_idx];
                let title = wide(&format!(
                    "EVE Screensaver — {} ({})  [←/→ Scene · Space Pause · Esc Exit]",
                    s.name, s.region
                ));
                unsafe {
                    let _ = SetWindowTextW(target.hwnd, PCWSTR(title.as_ptr()));
                }
            }

            // Background preload the next scene's EVE assets halfway through the current shot
            if target.shot_elapsed > duration_secs * 0.45 && target.preloaded_for != next_idx {
                target.preloaded_for = next_idx;
                let keys = crate::scenes::build_shot(next_idx, 0.0, target.next_seed).required_assets();
                let assets = studio.assets.clone();
                std::thread::spawn(move || {
                    assets.preload_keys(&keys);
                });
            }

            // Mark for multi-monitor safe asset reclamation once dissolve completes
            if target.dissolve > 0.0 {
                target.dissolve = (target.dissolve - raw_dt / dissolve_secs).max(0.0);
                if target.dissolve == 0.0 {
                    should_reclaim = true;
                }
            }

            let u = (target.shot_elapsed / duration_secs).clamp(0.0, 1.0);
            let scene = crate::scenes::build_shot(cur_idx, u, target.cur_seed);
            target
                .renderer
                .render_scene(&studio, &scene, false)
                .with_context(|| format!("Rendering scene '{}'", SHOTS[cur_idx].name))?;

            let mix = if target.dissolve > 0.0 {
                let x = target.dissolve;
                x * x * (3.0 - 2.0 * x)
            } else {
                0.0
            };
            target.renderer.present(
                &studio,
                &target.back_rtv,
                target.out_w,
                target.out_h,
                mix,
                fade_in,
            );
            unsafe {
                let _ = target.swap_chain.Present(
                    if target_fps == 0 { 1 } else { 0 },
                    DXGI_PRESENT(0),
                );
            }
        }

        // Reclaim unused GPU assets ONLY if not needed by ANY monitor's active or next scene!
        if should_reclaim {
            let mut keep: HashSet<String> = HashSet::new();
            for target in &targets {
                let cur_idx = target.playlist[target.cursor] % SHOTS.len();
                let next_idx = target.playlist[(target.cursor + 1) % target.playlist.len()] % SHOTS.len();
                for k in crate::scenes::build_shot(cur_idx, 0.0, target.cur_seed).required_assets() {
                    keep.insert(k);
                }
                for k in crate::scenes::build_shot(next_idx, 0.0, target.next_seed).required_assets() {
                    keep.insert(k);
                }
            }
            studio.assets.retain(&keep);
        }

        if let Some(budget) = frame_budget {
            let spent = now.elapsed();
            if spent < budget {
                std::thread::sleep(budget - spent);
            }
        }
    }

    if mode == RunMode::Screensaver {
        unsafe {
            ShowCursor(true);
        }
    }
    for t in targets {
        unsafe {
            let _ = DestroyWindow(t.hwnd);
        }
    }
    Ok(())
}
