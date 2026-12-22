use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView;
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, IDXGISwapChain1};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH,
    DEFAULT_QUALITY, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD,
    FillRect, FrameRect, HBRUSH, HDC, HFONT, HGDIOBJ, HPEN, InvalidateRect, LineTo, MoveToEx,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, ScreenToClient, SelectObject, SetBkColor, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_COMBOBOXEDIT, ODS_DISABLED, ODS_SELECTED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SPACE;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_OWNERDRAW, CB_ADDSTRING, CB_GETCURSEL, CB_GETLBTEXT, CB_GETLBTEXTLEN,
    CB_SETCURSEL, CB_SETITEMHEIGHT, CBN_SELCHANGE, CBS_DROPDOWNLIST, CBS_HASSTRINGS,
    CBS_OWNERDRAWFIXED, CS_HREDRAW, CS_VREDRAW, CallWindowProcW, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, GWLP_WNDPROC, GetClientRect, GetCursorPos,
    GetSystemMetrics, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IDC_ARROW,
    LB_ADDSTRING, LB_GETCURSEL, LB_GETITEMRECT, LB_GETTOPINDEX, LB_SETCURSEL, LB_SETITEMHEIGHT,
    LB_SETTOPINDEX, LBN_DBLCLK, LBN_SELCHANGE, LBS_HASSTRINGS, LBS_NOTIFY, LBS_OWNERDRAWFIXED,
    LoadCursorW, MSG, PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassW, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    ShowWindow, TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT,
    WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MEASUREITEM, WM_PAINT, WM_SETFONT, WNDCLASSW, WNDPROC, WS_CAPTION,
    WS_CHILD, WS_CLIPCHILDREN, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{PCWSTR, w};

use crate::eve::EveInstall;
use crate::gfx::create_swap_chain;
use crate::gfx::renderer::{Renderer, Studio};
use crate::scenes::build_shot;
use crate::scenes::shots::SHOTS;
use crate::settings::{
    DURATIONS, PLAYLIST_CUSTOM_INDEX, PLAYLIST_NAMES, QUALITY_NAMES, RATES, SCENE_COUNT, Settings,
    detect_eve_install, playlist_collection, resolve_eve_cache_root,
};
use crate::win::{RunMode, enable_dpi_awareness, run, show_error_box};

// ============================================================================
// EVE Online Photon UI Color Palette (Win32 COLORREF = 0x00BBGGRR)
// ============================================================================
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

const BG_DEEP: COLORREF = rgb(10, 14, 20);
const BG_HEADER: COLORREF = rgb(13, 19, 28);
const BG_PANEL: COLORREF = rgb(17, 24, 33);
const BG_INPUT: COLORREF = rgb(12, 18, 26);
const BG_ROW_ALT: COLORREF = rgb(15, 22, 31);
const BG_ROW_CHECKED: COLORREF = rgb(18, 30, 42);
const BG_ROW_ACTIVE: COLORREF = rgb(22, 48, 68);
const BG_BTN: COLORREF = rgb(22, 32, 44);
const BG_BTN_HOVER: COLORREF = rgb(31, 49, 68);
const BG_BTN_PRIMARY: COLORREF = rgb(20, 68, 96);
const BG_BTN_PRIMARY_HOVER: COLORREF = rgb(28, 92, 128);
const BORDER_DIM: COLORREF = rgb(34, 50, 68);
const BORDER_BRIGHT: COLORREF = rgb(52, 82, 110);
const ACCENT_CYAN: COLORREF = rgb(74, 198, 240);
const ACCENT_GOLD: COLORREF = rgb(230, 169, 59);
const ACCENT_GREEN: COLORREF = rgb(70, 214, 150);
const ACCENT_ORANGE: COLORREF = rgb(240, 146, 66);
const ACCENT_VIOLET: COLORREF = rgb(154, 134, 245);
const TEXT_BRIGHT: COLORREF = rgb(237, 244, 252);
const TEXT_MUTED: COLORREF = rgb(136, 158, 182);
const TEXT_DIM: COLORREF = rgb(86, 108, 132);

// ============================================================================
// Control IDs & Layout Metrics
// ============================================================================
const WIN_W: i32 = 1120;
const WIN_H: i32 = 724;

const VP_X: i32 = 480;
const VP_Y: i32 = 96;
const VP_W: i32 = 608;
const VP_H: i32 = 342; // Exact 16:9

const ID_EVE_EDIT: i32 = 101;
const ID_BROWSE_BTN: i32 = 102;
const ID_DETECT_BTN: i32 = 103;
const ID_PLAYLIST_CB: i32 = 105;
const ID_SCENES_LB: i32 = 106;
const ID_DURATION_CB: i32 = 107;
const ID_RATE_CB: i32 = 108;
const ID_QUALITY_CB: i32 = 109;
const ID_SHUFFLE_CHK: i32 = 110;
const ID_INDEP_CHK: i32 = 111;
const ID_PREVIEW_BTN: i32 = 112;
const ID_SAVE_BTN: i32 = 113;
const ID_CANCEL_BTN: i32 = 114;
const ID_RANDOMIZE_CHK: i32 = 115;
const ID_ALL_BTN: i32 = 116;
const ID_NONE_BTN: i32 = 117;
const ID_PREV_SCENE_BTN: i32 = 118;
const ID_NEXT_SCENE_BTN: i32 = 119;
const ID_REROLL_BTN: i32 = 120;
const ID_PAUSE_BTN: i32 = 121;
const ID_RESET_SEED_BTN: i32 = 122;

#[derive(Clone, Copy)]
enum SceneCategory {
    Battle,
    Station,
    Capital,
    Patrol,
}

fn scene_category(idx: usize) -> SceneCategory {
    match idx {
        24..=37 => SceneCategory::Battle,
        1 | 7 | 8 | 16..=23 | 40 | 41 | 48 | 51 => SceneCategory::Station,
        9 | 10 | 12 | 15 | 38 | 39 | 42..=45 | 49 | 53 => SceneCategory::Capital,
        _ => SceneCategory::Patrol,
    }
}

fn category_badge(cat: SceneCategory) -> (&'static str, COLORREF) {
    match cat {
        SceneCategory::Battle => ("BATTLE", ACCENT_GOLD),
        SceneCategory::Station => ("STATION", ACCENT_GREEN),
        SceneCategory::Capital => ("CAPITAL", ACCENT_ORANGE),
        SceneCategory::Patrol => ("PATROL", ACCENT_VIOLET),
    }
}

struct Theme {
    font_title: HFONT,
    font_section: HFONT,
    font_bold: HFONT,
    font_regular: HFONT,
    font_small: HFONT,
    font_badge: HFONT,
    br_deep: HBRUSH,
    br_header: HBRUSH,
    br_panel: HBRUSH,
    br_input: HBRUSH,
    br_row_alt: HBRUSH,
    br_row_checked: HBRUSH,
    br_row_active: HBRUSH,
    br_btn: HBRUSH,
    br_btn_hover: HBRUSH,
    br_btn_pri: HBRUSH,
    br_btn_pri_hover: HBRUSH,
    br_cyan: HBRUSH,
    br_border_dim: HBRUSH,
    br_border_bright: HBRUSH,
    pen_dim: HPEN,
    pen_cyan: HPEN,
}

impl Theme {
    fn new() -> Self {
        let make_font = |height: i32, weight: u32| unsafe {
            CreateFontW(
                height,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                0,
                DEFAULT_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
                w!("Segoe UI"),
            )
        };
        unsafe {
            Self {
                font_title: make_font(-20, FW_BOLD.0),
                font_section: make_font(-12, FW_BOLD.0),
                font_bold: make_font(-14, FW_SEMIBOLD.0),
                font_regular: make_font(-14, FW_NORMAL.0),
                font_small: make_font(-12, FW_NORMAL.0),
                font_badge: make_font(-10, FW_BOLD.0),
                br_deep: CreateSolidBrush(BG_DEEP),
                br_header: CreateSolidBrush(BG_HEADER),
                br_panel: CreateSolidBrush(BG_PANEL),
                br_input: CreateSolidBrush(BG_INPUT),
                br_row_alt: CreateSolidBrush(BG_ROW_ALT),
                br_row_checked: CreateSolidBrush(BG_ROW_CHECKED),
                br_row_active: CreateSolidBrush(BG_ROW_ACTIVE),
                br_btn: CreateSolidBrush(BG_BTN),
                br_btn_hover: CreateSolidBrush(BG_BTN_HOVER),
                br_btn_pri: CreateSolidBrush(BG_BTN_PRIMARY),
                br_btn_pri_hover: CreateSolidBrush(BG_BTN_PRIMARY_HOVER),
                br_cyan: CreateSolidBrush(ACCENT_CYAN),
                br_border_dim: CreateSolidBrush(BORDER_DIM),
                br_border_bright: CreateSolidBrush(BORDER_BRIGHT),
                pen_dim: CreatePen(PS_SOLID, 1, BORDER_DIM),
                pen_cyan: CreatePen(PS_SOLID, 2, ACCENT_CYAN),
            }
        }
    }
}

impl Drop for Theme {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.font_title.0));
            let _ = DeleteObject(HGDIOBJ(self.font_section.0));
            let _ = DeleteObject(HGDIOBJ(self.font_bold.0));
            let _ = DeleteObject(HGDIOBJ(self.font_regular.0));
            let _ = DeleteObject(HGDIOBJ(self.font_small.0));
            let _ = DeleteObject(HGDIOBJ(self.font_badge.0));
            let _ = DeleteObject(HGDIOBJ(self.br_deep.0));
            let _ = DeleteObject(HGDIOBJ(self.br_header.0));
            let _ = DeleteObject(HGDIOBJ(self.br_panel.0));
            let _ = DeleteObject(HGDIOBJ(self.br_input.0));
            let _ = DeleteObject(HGDIOBJ(self.br_row_alt.0));
            let _ = DeleteObject(HGDIOBJ(self.br_row_checked.0));
            let _ = DeleteObject(HGDIOBJ(self.br_row_active.0));
            let _ = DeleteObject(HGDIOBJ(self.br_btn.0));
            let _ = DeleteObject(HGDIOBJ(self.br_btn_hover.0));
            let _ = DeleteObject(HGDIOBJ(self.br_btn_pri.0));
            let _ = DeleteObject(HGDIOBJ(self.br_btn_pri_hover.0));
            let _ = DeleteObject(HGDIOBJ(self.br_cyan.0));
            let _ = DeleteObject(HGDIOBJ(self.br_border_dim.0));
            let _ = DeleteObject(HGDIOBJ(self.br_border_bright.0));
            let _ = DeleteObject(HGDIOBJ(self.pen_dim.0));
            let _ = DeleteObject(HGDIOBJ(self.pen_cyan.0));
        }
    }
}

struct DialogState {
    settings: Settings,
    theme: Theme,
    hwnd: HWND,
    h_vp: HWND,
    h_eve_edit: HWND,
    h_playlist_cb: HWND,
    h_scenes_lb: HWND,
    h_duration_cb: HWND,
    h_rate_cb: HWND,
    h_quality_cb: HWND,
    h_shuffle_chk: HWND,
    h_indep_chk: HWND,
    h_randomize_cb: HWND,
    h_pause_btn: HWND,

    scene_checked: [bool; SCENE_COUNT],
    shuffle_val: bool,
    indep_val: bool,
    randomize_val: bool,

    // Live EVE status
    eve_valid: bool,
    eve_status_text: String,
    eve_path_dirty: bool,

    // Inline 3D preview controls
    preview_idx: usize,
    preview_seed: u64,
    preview_paused: bool,
    preview_dirty: bool,
    preview_status: String,

    // Full preview launch on exit
    preview_requested: bool,
}

unsafe impl Send for DialogState {}

static STATE: Mutex<Option<DialogState>> = Mutex::new(None);
static DIALOG_QUIT: AtomicBool = AtomicBool::new(false);
static ORIG_LB_PROC: Mutex<Option<isize>> = Mutex::new(None);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_edit_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied as usize])
    }
}

fn set_text(hwnd: HWND, text: &str) {
    let w = wide(text);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
    }
}

fn set_font(hwnd: HWND, font: HFONT) {
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    }
}

/// Applies Windows 10/11 native dark scrollbars & combobox theme via `uxtheme.dll`.
fn apply_dark_theme(hwnd: HWND) {
    unsafe {
        if let Ok(dll) = LoadLibraryW(w!("uxtheme.dll")) {
            if let Some(proc_addr) = GetProcAddress(dll, windows::core::s!("SetWindowTheme")) {
                type SetWindowThemeFn =
                    unsafe extern "system" fn(HWND, PCWSTR, PCWSTR) -> windows::core::HRESULT;
                let func: SetWindowThemeFn = std::mem::transmute(proc_addr);
                let _ = func(hwnd, w!("DarkMode_Explorer"), PCWSTR::null());
            }
        }
    }
}

fn draw_text_rect(hdc: HDC, text: &str, rc: RECT, color: COLORREF, font: HFONT, flags: u32) {
    let mut r = rc;
    let mut w = wide(text);
    let end = w.len().saturating_sub(1);
    unsafe {
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, color);
        let _ = DrawTextW(
            hdc,
            &mut w[..end],
            &mut r,
            windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(flags),
        );
        SelectObject(hdc, old);
    }
}

fn browse_folder(owner: HWND) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> Option<String> {
            let dlg: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut opts = dlg.GetOptions().ok()?;
            opts |= FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM;
            dlg.SetOptions(opts).ok()?;
            dlg.SetTitle(w!("Select EVE Online Installation Folder (contains ResFiles and tq)"))
                .ok()?;
            dlg.Show(owner).ok()?;
            let item = dlg.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = pwstr.to_string().ok()?;
            CoTaskMemFree(Some(pwstr.0 as *const _));
            Some(path)
        })();
        CoUninitialize();
        res
    }
}

fn refresh_eve_status(st: &mut DialogState) {
    let path_str = get_edit_text(st.h_eve_edit);
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        st.eve_valid = false;
        st.eve_status_text = "NO EVE FOLDER SELECTED".to_string();
    } else if let Some(root) = resolve_eve_cache_root(Path::new(trimmed)) {
        match EveInstall::open(&root) {
            Ok(inst) => {
                st.eve_valid = true;
                st.eve_status_text = format!("{}  •  {} RESOURCES", root.display(), inst.len());
            }
            Err(_) => {
                st.eve_valid = false;
                st.eve_status_text = "INVALID EVE INDEX".to_string();
            }
        }
    } else {
        st.eve_valid = false;
        st.eve_status_text = "NEEDS ResFiles\\ AND tq\\resfileindex.txt".to_string();
    }
    st.eve_path_dirty = true;
    unsafe {
        let hdr = RECT {
            left: 0,
            top: 0,
            right: WIN_W,
            bottom: 56,
        };
        let _ = InvalidateRect(st.hwnd, Some(&hdr), false);
    }
}

fn invalidate_scene_header_and_info(st: &DialogState) {
    unsafe {
        let left_hdr = RECT {
            left: 16,
            top: 66,
            right: 452,
            bottom: 98,
        };
        let info_bar = RECT {
            left: 468,
            top: 66,
            right: 1104,
            bottom: 472,
        };
        let _ = InvalidateRect(st.hwnd, Some(&left_hdr), false);
        let _ = InvalidateRect(st.hwnd, Some(&info_bar), false);
    }
}

fn sync_checked_from_collection(st: &mut DialogState, collection: usize) {
    st.scene_checked = [false; SCENE_COUNT];
    let active: Vec<usize> = if collection == PLAYLIST_CUSTOM_INDEX {
        st.settings
            .selected
            .clone()
            .unwrap_or_else(|| playlist_collection(0).to_vec())
    } else {
        playlist_collection(collection).to_vec()
    };
    let mut first_selected: Option<usize> = None;
    for idx in active {
        if idx < SCENE_COUNT {
            st.scene_checked[idx] = true;
            first_selected = Some(match first_selected {
                Some(cur) => cur.min(idx),
                None => idx,
            });
        }
    }
    if let Some(first) = first_selected {
        st.preview_idx = first;
        st.preview_dirty = true;
        unsafe {
            SendMessageW(st.h_scenes_lb, LB_SETCURSEL, WPARAM(first), LPARAM(0));
            SendMessageW(st.h_scenes_lb, LB_SETTOPINDEX, WPARAM(first), LPARAM(0));
        }
    }
    unsafe {
        let _ = InvalidateRect(st.h_scenes_lb, None, false);
    }
    invalidate_scene_header_and_info(st);
}

fn toggle_scene_checked(st: &mut DialogState, idx: usize) {
    if idx >= SCENE_COUNT {
        return;
    }
    st.scene_checked[idx] = !st.scene_checked[idx];
    unsafe {
        SendMessageW(
            st.h_playlist_cb,
            CB_SETCURSEL,
            WPARAM(PLAYLIST_CUSTOM_INDEX),
            LPARAM(0),
        );
        let _ = InvalidateRect(st.h_scenes_lb, None, false);
    }
    invalidate_scene_header_and_info(st);
}

fn select_preview_scene(st: &mut DialogState, idx: usize) {
    let idx = idx % SCENE_COUNT;
    st.preview_idx = idx;
    st.preview_dirty = true;
    unsafe {
        SendMessageW(st.h_scenes_lb, LB_SETCURSEL, WPARAM(idx), LPARAM(0));
        // Keep selected row visible in the listbox
        let top = SendMessageW(st.h_scenes_lb, LB_GETTOPINDEX, WPARAM(0), LPARAM(0)).0 as usize;
        if idx < top || idx >= top + 17 {
            SendMessageW(st.h_scenes_lb, LB_SETTOPINDEX, WPARAM(idx.saturating_sub(3)), LPARAM(0));
        }
        let _ = InvalidateRect(st.h_scenes_lb, None, false);
    }
    invalidate_scene_header_and_info(st);
}

fn collect_settings_from_ui(st: &DialogState) -> Settings {
    let mut s = st.settings.clone();
    s.eve_path = get_edit_text(st.h_eve_edit).trim().to_string();
    unsafe {
        let pl = SendMessageW(st.h_playlist_cb, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
        s.collection = pl.min(PLAYLIST_CUSTOM_INDEX);
        let dur_idx = SendMessageW(st.h_duration_cb, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
        s.length = DURATIONS.get(dur_idx).copied().unwrap_or(40);
        let rate_idx = SendMessageW(st.h_rate_cb, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
        s.rate = RATES.get(rate_idx).copied().unwrap_or(60);
        let qual_idx = SendMessageW(st.h_quality_cb, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
        s.quality = qual_idx.min(QUALITY_NAMES.len() - 1);
    }
    s.shuffle = st.shuffle_val;
    s.independent = st.indep_val;
    s.randomize = st.randomize_val;

    if s.collection == PLAYLIST_CUSTOM_INDEX {
        let sel: Vec<usize> = st
            .scene_checked
            .iter()
            .enumerate()
            .filter_map(|(i, &on)| on.then_some(i))
            .collect();
        s.selected = if sel.is_empty() { None } else { Some(sel) };
    } else {
        s.selected = None;
    }
    s.validate()
}

// ============================================================================
// Subclassed ListBox Proc: click left checkbox region (x < 30) or Space to toggle!
// ============================================================================
unsafe extern "system" fn listbox_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_LBUTTONDOWN {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        if x < 30 {
            // Find clicked item index via item rects
            let top = unsafe { SendMessageW(hwnd, LB_GETTOPINDEX, WPARAM(0), LPARAM(0)).0 as usize };
            for i in top..(top + 22).min(SCENE_COUNT) {
                let mut rc = RECT::default();
                let res = unsafe {
                    SendMessageW(
                        hwnd,
                        LB_GETITEMRECT,
                        WPARAM(i),
                        LPARAM(&mut rc as *mut _ as isize),
                    )
                };
                if res.0 != -1 && y >= rc.top && y < rc.bottom {
                    if let Ok(mut guard) = STATE.lock() {
                        if let Some(st) = guard.as_mut() {
                            toggle_scene_checked(st, i);
                            select_preview_scene(st, i);
                        }
                    }
                    return LRESULT(0);
                }
            }
        }
    } else if msg == WM_KEYDOWN && wparam.0 as u16 == VK_SPACE.0 {
        let cur = unsafe { SendMessageW(hwnd, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0 };
        if cur >= 0 && (cur as usize) < SCENE_COUNT {
            if let Ok(mut guard) = STATE.lock() {
                if let Some(st) = guard.as_mut() {
                    toggle_scene_checked(st, cur as usize);
                }
            }
            return LRESULT(0);
        }
    }

    let orig = *ORIG_LB_PROC.lock().unwrap();
    if let Some(p) = orig {
        let f: WNDPROC = unsafe { std::mem::transmute(p) };
        unsafe { CallWindowProcW(f, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

// ============================================================================
// Custom Painting Helpers (EVE Photon Cards, Buttons, Checkboxes, List Rows)
// ============================================================================
fn paint_panel_card(hdc: HDC, theme: &Theme, rc: RECT, title: &str, right_text: Option<&str>) {
    unsafe {
        FillRect(hdc, &rc, theme.br_panel);
        FrameRect(hdc, &rc, theme.br_border_dim);
        // Subtle 2px Photon cyan accent notch on top-left corner of each panel
        let accent = RECT {
            left: rc.left,
            top: rc.top,
            right: (rc.left + 44).min(rc.right),
            bottom: rc.top + 2,
        };
        FillRect(hdc, &accent, theme.br_cyan);
    }
    let title_rc = RECT {
        left: rc.left + 12,
        top: rc.top + 6,
        right: rc.right - 12,
        bottom: rc.top + 24,
    };
    draw_text_rect(
        hdc,
        title,
        title_rc,
        ACCENT_CYAN,
        theme.font_section,
        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
    );
    if let Some(rt) = right_text {
        draw_text_rect(
            hdc,
            rt,
            title_rc,
            TEXT_MUTED,
            theme.font_small,
            (DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
        );
    }
}

fn paint_viewport_reticle(hdc: HDC, theme: &Theme) {
    let rc = RECT {
        left: VP_X - 2,
        top: VP_Y - 2,
        right: VP_X + VP_W + 2,
        bottom: VP_Y + VP_H + 2,
    };
    unsafe {
        FrameRect(hdc, &rc, theme.br_border_bright);
        let old_pen = SelectObject(hdc, HGDIOBJ(theme.pen_cyan.0));
        let len = 12;
        // Top-left bracket
        let _ = MoveToEx(hdc, rc.left, rc.top + len, None);
        let _ = LineTo(hdc, rc.left, rc.top);
        let _ = LineTo(hdc, rc.left + len, rc.top);
        // Top-right bracket
        let _ = MoveToEx(hdc, rc.right - len - 1, rc.top, None);
        let _ = LineTo(hdc, rc.right - 1, rc.top);
        let _ = LineTo(hdc, rc.right - 1, rc.top + len);
        // Bottom-left bracket
        let _ = MoveToEx(hdc, rc.left, rc.bottom - len - 1, None);
        let _ = LineTo(hdc, rc.left, rc.bottom - 1);
        let _ = LineTo(hdc, rc.left + len, rc.bottom - 1);
        // Bottom-right bracket
        let _ = MoveToEx(hdc, rc.right - len - 1, rc.bottom - 1, None);
        let _ = LineTo(hdc, rc.right - 1, rc.bottom - 1);
        let _ = LineTo(hdc, rc.right - 1, rc.bottom - len - 1);
        SelectObject(hdc, old_pen);
    }
}

fn is_cursor_over(hwnd: HWND) -> bool {
    unsafe {
        let mut pt = POINT::default();
        let mut rc = RECT::default();
        if GetCursorPos(&mut pt).is_ok() && GetWindowRect(hwnd, &mut rc).is_ok() {
            pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom
        } else {
            false
        }
    }
}

fn draw_owner_button(dis: &DRAWITEMSTRUCT, st: &DialogState) {
    let id = dis.CtlID as i32;
    let rc = dis.rcItem;
    let hdc = dis.hDC;
    let hovered = is_cursor_over(dis.hwndItem);
    let pressed = (dis.itemState.0 & ODS_SELECTED.0) != 0;
    let disabled = (dis.itemState.0 & ODS_DISABLED.0) != 0;

    // Custom EVE Photon toggle checkboxes
    if matches!(id, ID_SHUFFLE_CHK | ID_INDEP_CHK | ID_RANDOMIZE_CHK) {
        let checked = match id {
            ID_SHUFFLE_CHK => st.shuffle_val,
            ID_INDEP_CHK => st.indep_val,
            _ => st.randomize_val,
        };
        unsafe {
            FillRect(hdc, &rc, st.theme.br_panel);
        }
        let cy = (rc.top + rc.bottom) / 2;
        let box_rc = RECT {
            left: rc.left + 2,
            top: cy - 7,
            right: rc.left + 16,
            bottom: cy + 7,
        };
        unsafe {
            FillRect(hdc, &box_rc, if checked { st.theme.br_cyan } else { st.theme.br_input });
            FrameRect(
                hdc,
                &box_rc,
                if checked || hovered {
                    st.theme.br_cyan
                } else {
                    st.theme.br_border_bright
                },
            );
            if checked {
                let inner = RECT {
                    left: box_rc.left + 3,
                    top: box_rc.top + 3,
                    right: box_rc.right - 3,
                    bottom: box_rc.bottom - 3,
                };
                FillRect(hdc, &inner, st.theme.br_deep);
                let dot = RECT {
                    left: box_rc.left + 5,
                    top: box_rc.top + 5,
                    right: box_rc.right - 5,
                    bottom: box_rc.bottom - 5,
                };
                FillRect(hdc, &dot, st.theme.br_cyan);
            }
        }
        let label = get_edit_text(dis.hwndItem);
        let txt_rc = RECT {
            left: rc.left + 23,
            top: rc.top,
            right: rc.right,
            bottom: rc.bottom,
        };
        draw_text_rect(
            hdc,
            &label,
            txt_rc,
            if checked { TEXT_BRIGHT } else { TEXT_MUTED },
            st.theme.font_regular,
            (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
        );
        return;
    }

    let is_primary = id == ID_SAVE_BTN;
    let is_accent = matches!(id, ID_PREVIEW_BTN | ID_REROLL_BTN);
    let bg = if is_primary {
        if pressed || hovered {
            st.theme.br_btn_pri_hover
        } else {
            st.theme.br_btn_pri
        }
    } else if pressed || hovered {
        st.theme.br_btn_hover
    } else {
        st.theme.br_btn
    };
    let border = if is_primary || (is_accent && hovered) {
        st.theme.br_cyan
    } else if hovered {
        st.theme.br_border_bright
    } else {
        st.theme.br_border_dim
    };

    unsafe {
        FillRect(hdc, &rc, bg);
        FrameRect(hdc, &rc, border);
        if is_primary {
            let top_bar = RECT {
                left: rc.left + 1,
                top: rc.top + 1,
                right: rc.right - 1,
                bottom: rc.top + 3,
            };
            FillRect(hdc, &top_bar, st.theme.br_cyan);
        }
    }
    let label = get_edit_text(dis.hwndItem);
    let txt_col = if disabled {
        TEXT_DIM
    } else if is_primary {
        TEXT_BRIGHT
    } else if is_accent {
        ACCENT_CYAN
    } else {
        TEXT_BRIGHT
    };
    let font = if is_primary || is_accent {
        st.theme.font_bold
    } else {
        st.theme.font_small
    };
    draw_text_rect(
        hdc,
        &label,
        rc,
        txt_col,
        font,
        (DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
    );
}

fn draw_owner_scene_row(dis: &DRAWITEMSTRUCT, st: &DialogState) {
    let idx = dis.itemID as usize;
    if idx >= SHOTS.len() {
        return;
    }
    let rc = dis.rcItem;
    let hdc = dis.hDC;
    let is_active = idx == st.preview_idx || (dis.itemState.0 & ODS_SELECTED.0) != 0;
    let is_checked = st.scene_checked[idx];

    let bg = if is_active {
        st.theme.br_row_active
    } else if is_checked {
        if idx % 2 == 0 {
            st.theme.br_row_checked
        } else {
            st.theme.br_panel
        }
    } else if idx % 2 == 0 {
        st.theme.br_input
    } else {
        st.theme.br_row_alt
    };

    unsafe {
        FillRect(hdc, &rc, bg);
        if is_active {
            let bar = RECT {
                left: rc.left,
                top: rc.top,
                right: rc.left + 3,
                bottom: rc.bottom,
            };
            FillRect(hdc, &bar, st.theme.br_cyan);
        }
    }

    // Custom checkbox square (x = 9..22)
    let cy = (rc.top + rc.bottom) / 2;
    let cb = RECT {
        left: rc.left + 9,
        top: cy - 6,
        right: rc.left + 21,
        bottom: cy + 6,
    };
    unsafe {
        FillRect(hdc, &cb, if is_checked { st.theme.br_cyan } else { st.theme.br_deep });
        FrameRect(
            hdc,
            &cb,
            if is_checked {
                st.theme.br_cyan
            } else {
                st.theme.br_border_bright
            },
        );
        if is_checked {
            let inset = RECT {
                left: cb.left + 3,
                top: cb.top + 3,
                right: cb.right - 3,
                bottom: cb.bottom - 3,
            };
            FillRect(hdc, &inset, st.theme.br_deep);
            let core = RECT {
                left: cb.left + 5,
                top: cb.top + 5,
                right: cb.right - 5,
                bottom: cb.bottom - 5,
            };
            FillRect(hdc, &core, st.theme.br_cyan);
        }
    }

    // Scene index (`00`..`53`)
    let num_rc = RECT {
        left: rc.left + 27,
        top: rc.top,
        right: rc.left + 49,
        bottom: rc.bottom,
    };
    draw_text_rect(
        hdc,
        &format!("{:02}", idx),
        num_rc,
        if is_active { ACCENT_CYAN } else { TEXT_DIM },
        st.theme.font_small,
        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
    );

    // Category badge on the right
    let (badge_txt, badge_col) = category_badge(scene_category(idx));
    let badge_rc = RECT {
        left: rc.right - 64,
        top: cy - 8,
        right: rc.right - 8,
        bottom: cy + 8,
    };
    unsafe {
        let br_badge_bg = CreateSolidBrush(BG_DEEP);
        let br_badge_fr = CreateSolidBrush(badge_col);
        FillRect(hdc, &badge_rc, br_badge_bg);
        FrameRect(hdc, &badge_rc, br_badge_fr);
        let _ = DeleteObject(HGDIOBJ(br_badge_bg.0));
        let _ = DeleteObject(HGDIOBJ(br_badge_fr.0));
    }
    draw_text_rect(
        hdc,
        badge_txt,
        badge_rc,
        badge_col,
        st.theme.font_badge,
        (DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
    );

    // Scene title + region
    let shot = &SHOTS[idx];
    let title_rc = RECT {
        left: rc.left + 52,
        top: rc.top,
        right: rc.right - 70,
        bottom: rc.bottom,
    };
    let label = format!("{}  —  {}", shot.name, shot.region);
    draw_text_rect(
        hdc,
        &label,
        title_rc,
        if is_active {
            TEXT_BRIGHT
        } else if is_checked {
            rgb(210, 224, 238)
        } else {
            TEXT_MUTED
        },
        if is_active {
            st.theme.font_bold
        } else {
            st.theme.font_small
        },
        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
    );
}

fn draw_owner_combobox(dis: &DRAWITEMSTRUCT, st: &DialogState) {
    let rc = dis.rcItem;
    let hdc = dis.hDC;
    let is_sel = (dis.itemState.0 & ODS_SELECTED.0) != 0;
    let is_edit = (dis.itemState.0 & ODS_COMBOBOXEDIT.0) != 0;

    let bg = if is_sel && !is_edit {
        st.theme.br_row_active
    } else {
        st.theme.br_input
    };
    unsafe {
        FillRect(hdc, &rc, bg);
    }

    if dis.itemID != u32::MAX {
        let len = unsafe {
            SendMessageW(
                dis.hwndItem,
                CB_GETLBTEXTLEN,
                WPARAM(dis.itemID as usize),
                LPARAM(0),
            )
            .0
        };
        if len > 0 {
            let mut buf = vec![0u16; (len + 1) as usize];
            unsafe {
                SendMessageW(
                    dis.hwndItem,
                    CB_GETLBTEXT,
                    WPARAM(dis.itemID as usize),
                    LPARAM(buf.as_mut_ptr() as isize),
                );
            }
            let text = String::from_utf16_lossy(&buf[..len as usize]);
            let txt_rc = RECT {
                left: rc.left + 8,
                top: rc.top,
                right: rc.right - 6,
                bottom: rc.bottom,
            };
            draw_text_rect(
                hdc,
                &text,
                txt_rc,
                if is_sel || is_edit {
                    TEXT_BRIGHT
                } else {
                    rgb(200, 214, 230)
                },
                st.theme.font_small,
                (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
            );
        }
    }
}

// ============================================================================
// Main Dialog Window Procedure
// ============================================================================
unsafe extern "system" fn cfg_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            if let Ok(guard) = STATE.lock() {
                if let Some(st) = guard.as_ref() {
                    let mut client = RECT::default();
                    unsafe {
                        let _ = GetClientRect(hwnd, &mut client);
                        FillRect(hdc, &client, st.theme.br_deep);
                    }

                    // 1. Top EVE Photon Header Strip
                    let hdr = RECT {
                        left: 0,
                        top: 0,
                        right: client.right,
                        bottom: 54,
                    };
                    unsafe {
                        FillRect(hdc, &hdr, st.theme.br_header);
                        let top_line = RECT {
                            left: 0,
                            top: 0,
                            right: client.right,
                            bottom: 2,
                        };
                        FillRect(hdc, &top_line, st.theme.br_cyan);
                        let old_pen = SelectObject(hdc, HGDIOBJ(st.theme.pen_dim.0));
                        let _ = MoveToEx(hdc, 0, 54, None);
                        let _ = LineTo(hdc, client.right, 54);
                        SelectObject(hdc, old_pen);
                    }
                    draw_text_rect(
                        hdc,
                        "EVE SCREENSAVER",
                        RECT { left: 18, top: 8, right: 320, bottom: 34 },
                        TEXT_BRIGHT,
                        st.theme.font_title,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
                    );
                    draw_text_rect(
                        hdc,
                        "// DIRECTX 11 PBR CONFIGURATION  •  54 NEW EDEN SCENES",
                        RECT { left: 20, top: 33, right: 480, bottom: 50 },
                        ACCENT_CYAN,
                        st.theme.font_badge,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
                    );

                    // EVE install status pill in top-right header
                    let pill_col = if st.eve_valid { ACCENT_GREEN } else { ACCENT_ORANGE };
                    let pill_rc = RECT {
                        left: client.right - 310,
                        top: 14,
                        right: client.right - 16,
                        bottom: 40,
                    };
                    unsafe {
                        let br_fr = CreateSolidBrush(pill_col);
                        FillRect(hdc, &pill_rc, st.theme.br_deep);
                        FrameRect(hdc, &pill_rc, br_fr);
                        let _ = DeleteObject(HGDIOBJ(br_fr.0));
                    }
                    let dot = if st.eve_valid { "●  " } else { "▲  " };
                    draw_text_rect(
                        hdc,
                        &format!("{dot}{}", st.eve_status_text),
                        RECT {
                            left: pill_rc.left + 10,
                            top: pill_rc.top,
                            right: pill_rc.right - 10,
                            bottom: pill_rc.bottom,
                        },
                        pill_col,
                        st.theme.font_small,
                        (DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
                    );

                    // 2. Left Panel Card: Playlist & 54 Scenes
                    let checked_count = st.scene_checked.iter().filter(|&&b| b).count();
                    paint_panel_card(
                        hdc,
                        &st.theme,
                        RECT { left: 16, top: 66, right: 452, bottom: 656 },
                        "PLAYLIST & SCENES",
                        Some(&format!("{checked_count} / {} ACTIVE", SCENE_COUNT)),
                    );

                    // 3. Right Top Card: Live 3D DirectX 11 Inline Preview
                    paint_panel_card(
                        hdc,
                        &st.theme,
                        RECT { left: 468, top: 66, right: 1104, bottom: 484 },
                        "LIVE 3D PREVIEW",
                        Some(&st.preview_status),
                    );
                    paint_viewport_reticle(hdc, &st.theme);

                    // Preview metadata readout beneath viewport
                    let shot = &SHOTS[st.preview_idx % SHOTS.len()];
                    let seed_txt = if st.preview_seed == 0 {
                        "Canonical".to_string()
                    } else {
                        format!("Seed #{}", st.preview_seed % 100_000)
                    };
                    draw_text_rect(
                        hdc,
                        &format!("{:02}  {}", st.preview_idx, shot.name.to_uppercase()),
                        RECT { left: 480, top: 445, right: 775, bottom: 465 },
                        TEXT_BRIGHT,
                        st.theme.font_bold,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
                    );
                    draw_text_rect(
                        hdc,
                        &format!("{}  •  {}", shot.region, seed_txt),
                        RECT { left: 480, top: 463, right: 775, bottom: 480 },
                        TEXT_MUTED,
                        st.theme.font_small,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
                    );

                    // 4. Right Middle Card: EVE Online Installation
                    paint_panel_card(
                        hdc,
                        &st.theme,
                        RECT { left: 468, top: 494, right: 1104, bottom: 564 },
                        "EVE ONLINE INSTALLATION",
                        Some("Reads .sm_hi shaders & models at runtime"),
                    );
                    unsafe {
                        let edit_frame = RECT {
                            left: 479,
                            top: 523,
                            right: 893,
                            bottom: 553,
                        };
                        FrameRect(hdc, &edit_frame, st.theme.br_border_bright);
                    }

                    // 5. Right Lower Card: Playback & Multi-Monitor
                    paint_panel_card(
                        hdc,
                        &st.theme,
                        RECT { left: 468, top: 574, right: 1104, bottom: 656 },
                        "DISPLAY & RANDOMIZATION",
                        None,
                    );
                    draw_text_rect(
                        hdc,
                        "DURATION",
                        RECT { left: 480, top: 600, right: 548, bottom: 622 },
                        TEXT_MUTED,
                        st.theme.font_badge,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
                    );
                    draw_text_rect(
                        hdc,
                        "FPS CAP",
                        RECT { left: 682, top: 600, right: 736, bottom: 622 },
                        TEXT_MUTED,
                        st.theme.font_badge,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
                    );
                    draw_text_rect(
                        hdc,
                        "QUALITY",
                        RECT { left: 878, top: 600, right: 936, bottom: 622 },
                        TEXT_MUTED,
                        st.theme.font_badge,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
                    );

                    // 6. Footer Separator & Tip
                    unsafe {
                        let old_pen = SelectObject(hdc, HGDIOBJ(st.theme.pen_dim.0));
                        let _ = MoveToEx(hdc, 16, 668, None);
                        let _ = LineTo(hdc, client.right - 16, 668);
                        SelectObject(hdc, old_pen);
                    }
                    draw_text_rect(
                        hdc,
                        "Click any scene to preview live  •  Click checkbox or double-click to customize playlist",
                        RECT { left: 214, top: 676, right: 830, bottom: 712 },
                        TEXT_DIM,
                        st.theme.font_small,
                        (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
                    );
                }
            }
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_MEASUREITEM => {
            let mis = unsafe { &mut *(lparam.0 as *mut MEASUREITEMSTRUCT) };
            if mis.CtlID as i32 == ID_SCENES_LB {
                mis.itemHeight = 27;
            } else {
                mis.itemHeight = 22;
            }
            LRESULT(1)
        }
        WM_DRAWITEM => {
            let dis = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            if let Ok(guard) = STATE.lock() {
                if let Some(st) = guard.as_ref() {
                    let id = dis.CtlID as i32;
                    if id == ID_SCENES_LB {
                        draw_owner_scene_row(dis, st);
                    } else if matches!(id, ID_PLAYLIST_CB | ID_DURATION_CB | ID_RATE_CB | ID_QUALITY_CB) {
                        draw_owner_combobox(dis, st);
                    } else {
                        draw_owner_button(dis, st);
                    }
                }
            }
            LRESULT(1)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = HDC(wparam.0 as *mut _);
            if let Ok(guard) = STATE.lock() {
                if let Some(st) = guard.as_ref() {
                    unsafe {
                        SetTextColor(hdc, TEXT_BRIGHT);
                        SetBkColor(hdc, BG_INPUT);
                    }
                    return LRESULT(st.theme.br_input.0 as isize);
                }
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = HDC(wparam.0 as *mut _);
            if let Ok(guard) = STATE.lock() {
                if let Some(st) = guard.as_ref() {
                    unsafe {
                        SetTextColor(hdc, TEXT_BRIGHT);
                        SetBkColor(hdc, BG_PANEL);
                    }
                    return LRESULT(st.theme.br_panel.0 as isize);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            let mut guard = STATE.lock().unwrap();
            if let Some(st) = guard.as_mut() {
                match (id, code) {
                    (ID_BROWSE_BTN, BN_CLICKED) => {
                        drop(guard);
                        if let Some(folder) = browse_folder(hwnd) {
                            let mut g = STATE.lock().unwrap();
                            if let Some(st2) = g.as_mut() {
                                set_text(st2.h_eve_edit, &folder);
                                refresh_eve_status(st2);
                            }
                        }
                        return LRESULT(0);
                    }
                    (ID_DETECT_BTN, BN_CLICKED) => {
                        if let Some(found) = detect_eve_install() {
                            set_text(st.h_eve_edit, &found);
                        }
                        refresh_eve_status(st);
                    }
                    (ID_PLAYLIST_CB, CBN_SELCHANGE) => {
                        let sel = unsafe {
                            SendMessageW(st.h_playlist_cb, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0
                                as usize
                        };
                        sync_checked_from_collection(st, sel);
                    }
                    (ID_ALL_BTN, BN_CLICKED) => {
                        st.scene_checked = [true; SCENE_COUNT];
                        unsafe {
                            SendMessageW(
                                st.h_playlist_cb,
                                CB_SETCURSEL,
                                WPARAM(PLAYLIST_CUSTOM_INDEX),
                                LPARAM(0),
                            );
                            let _ = InvalidateRect(st.h_scenes_lb, None, false);
                        }
                        invalidate_scene_header_and_info(st);
                    }
                    (ID_NONE_BTN, BN_CLICKED) => {
                        st.scene_checked = [false; SCENE_COUNT];
                        unsafe {
                            SendMessageW(
                                st.h_playlist_cb,
                                CB_SETCURSEL,
                                WPARAM(PLAYLIST_CUSTOM_INDEX),
                                LPARAM(0),
                            );
                            let _ = InvalidateRect(st.h_scenes_lb, None, false);
                        }
                        invalidate_scene_header_and_info(st);
                    }
                    (ID_SCENES_LB, LBN_SELCHANGE) => {
                        let cur = unsafe {
                            SendMessageW(st.h_scenes_lb, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0
                        };
                        if cur >= 0 && (cur as usize) < SCENE_COUNT {
                            select_preview_scene(st, cur as usize);
                        }
                    }
                    (ID_SCENES_LB, LBN_DBLCLK) => {
                        let cur = unsafe {
                            SendMessageW(st.h_scenes_lb, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0
                        };
                        if cur >= 0 && (cur as usize) < SCENE_COUNT {
                            toggle_scene_checked(st, cur as usize);
                        }
                    }
                    (ID_PREV_SCENE_BTN, BN_CLICKED) => {
                        let next = (st.preview_idx + SCENE_COUNT - 1) % SCENE_COUNT;
                        select_preview_scene(st, next);
                    }
                    (ID_NEXT_SCENE_BTN, BN_CLICKED) => {
                        let next = (st.preview_idx + 1) % SCENE_COUNT;
                        select_preview_scene(st, next);
                    }
                    (ID_REROLL_BTN, BN_CLICKED) => {
                        st.preview_seed = rand::random::<u64>().max(1);
                        st.preview_dirty = true;
                        invalidate_scene_header_and_info(st);
                    }
                    (ID_RESET_SEED_BTN, BN_CLICKED) => {
                        st.preview_seed = 0;
                        st.preview_dirty = true;
                        invalidate_scene_header_and_info(st);
                    }
                    (ID_PAUSE_BTN, BN_CLICKED) => {
                        st.preview_paused = !st.preview_paused;
                        set_text(
                            st.h_pause_btn,
                            if st.preview_paused { "PLAY" } else { "PAUSE" },
                        );
                        unsafe {
                            let _ = InvalidateRect(st.h_pause_btn, None, false);
                        }
                    }
                    (ID_SHUFFLE_CHK, BN_CLICKED) => {
                        st.shuffle_val = !st.shuffle_val;
                        unsafe {
                            let _ = InvalidateRect(st.h_shuffle_chk, None, false);
                        }
                    }
                    (ID_INDEP_CHK, BN_CLICKED) => {
                        st.indep_val = !st.indep_val;
                        unsafe {
                            let _ = InvalidateRect(st.h_indep_chk, None, false);
                        }
                    }
                    (ID_RANDOMIZE_CHK, BN_CLICKED) => {
                        st.randomize_val = !st.randomize_val;
                        if !st.randomize_val {
                            st.preview_seed = 0;
                            st.preview_dirty = true;
                        } else if st.preview_seed == 0 {
                            st.preview_seed = rand::random::<u64>().max(1);
                            st.preview_dirty = true;
                        }
                        unsafe {
                            let _ = InvalidateRect(st.h_randomize_cb, None, false);
                        }
                        invalidate_scene_header_and_info(st);
                    }
                    (ID_PREVIEW_BTN, BN_CLICKED) => {
                        let new_s = collect_settings_from_ui(st);
                        let _ = new_s.save();
                        st.settings = new_s;
                        st.preview_requested = true;
                        DIALOG_QUIT.store(true, Ordering::SeqCst);
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    (ID_SAVE_BTN, BN_CLICKED) => {
                        let new_s = collect_settings_from_ui(st);
                        if let Err(e) = new_s.save() {
                            drop(guard);
                            show_error_box(
                                "EVE Screensaver Settings",
                                &format!("Failed to save settings: {e}"),
                            );
                            return LRESULT(0);
                        }
                        st.settings = new_s;
                        DIALOG_QUIT.store(true, Ordering::SeqCst);
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    (ID_CANCEL_BTN, BN_CLICKED) => {
                        DIALOG_QUIT.store(true, Ordering::SeqCst);
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            DIALOG_QUIT.store(true, Ordering::SeqCst);
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            DIALOG_QUIT.store(true, Ordering::SeqCst);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Child window procedure for the embedded DirectX 11 live preview viewport.
unsafe extern "system" fn vp_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut rc);
            }
            if let Ok(guard) = STATE.lock() {
                if let Some(st) = guard.as_ref() {
                    unsafe {
                        FillRect(hdc, &rc, st.theme.br_deep);
                    }
                    draw_text_rect(
                        hdc,
                        &st.preview_status,
                        rc,
                        TEXT_MUTED,
                        st.theme.font_bold,
                        (DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX).0,
                    );
                }
            }
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

struct InlinePreviewGpu {
    studio: Arc<Studio>,
    swap_chain: IDXGISwapChain1,
    back_rtv: ID3D11RenderTargetView,
    renderer: Renderer,
    loaded_root: PathBuf,
    active_idx: usize,
    active_seed: u64,
    u: f32,
    dissolve: f32,
    fade_in: f32,
}

pub fn show_settings_dialog() -> Result<()> {
    enable_dpi_awareness();
    DIALOG_QUIT.store(false, Ordering::SeqCst);
    let initial = Settings::load();

    let hinst = unsafe { GetModuleHandleW(None)? };
    let cls = w!("EveScreensaverPhotonConfig");
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(cfg_wnd_proc),
        hInstance: hinst.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: cls,
        ..Default::default()
    };
    let vp_cls = w!("EveScreensaverPhotonViewport");
    let vp_wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(vp_wnd_proc),
        hInstance: hinst.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: vp_cls,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
        let _ = RegisterClassW(&vp_wc);
    }

    let scr_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let scr_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let win_x = ((scr_w - (WIN_W + 16)) / 2).max(20);
    let win_y = ((scr_h - (WIN_H + 40)) / 2).max(20);

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            cls,
            w!("EVE Screensaver — Configuration"),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE | WS_CLIPCHILDREN,
            win_x,
            win_y,
            WIN_W + 16,
            WIN_H + 39,
            None,
            None,
            hinst,
            None,
        )?
    };

    // Enable native Windows 10/11 dark Photon titlebar & slate border
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let cap_col: u32 = BG_HEADER.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &cap_col as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let brd_col: u32 = BORDER_BRIGHT.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &brd_col as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }

    let theme = Theme::new();

    let make_ctrl = |class: PCWSTR,
                     text: &str,
                     style: u32,
                     x: i32,
                     y: i32,
                     w: i32,
                     h: i32,
                     id: i32,
                     font: HFONT|
     -> Result<HWND> {
        let wt = wide(text);
        let child = unsafe {
            CreateWindowExW(
                Default::default(),
                class,
                PCWSTR(wt.as_ptr()),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    WS_CHILD.0 | WS_VISIBLE.0 | style,
                ),
                x,
                y,
                w,
                h,
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HMENU(id as isize as *mut _),
                hinst,
                None,
            )?
        };
        set_font(child, font);
        Ok(child)
    };

    // Left column: Playlist combo, All/None buttons, 54-scene owner-drawn ListBox
    let h_playlist_cb = make_ctrl(
        w!("COMBOBOX"),
        "",
        CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32 | WS_TABSTOP.0,
        26,
        96,
        304,
        200,
        ID_PLAYLIST_CB,
        theme.font_small,
    )?;
    for (idx, name) in PLAYLIST_NAMES.iter().enumerate() {
        let label = match idx {
            0 => format!("{name}  ({})", playlist_collection(0).len()),
            1 => format!("{name}  ({})", playlist_collection(1).len()),
            2 => format!("{name}  ({})", playlist_collection(2).len()),
            3 => format!("{name}  ({})", playlist_collection(3).len()),
            _ => name.to_string(),
        };
        let w = wide(&label);
        unsafe {
            SendMessageW(h_playlist_cb, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
        }
    }
    unsafe {
        SendMessageW(h_playlist_cb, CB_SETITEMHEIGHT, WPARAM(usize::MAX), LPARAM(22));
        SendMessageW(h_playlist_cb, CB_SETCURSEL, WPARAM(initial.collection), LPARAM(0));
    }
    apply_dark_theme(h_playlist_cb);

    let _h_all_btn = make_ctrl(
        w!("BUTTON"),
        "ALL",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        338,
        96,
        48,
        28,
        ID_ALL_BTN,
        theme.font_small,
    )?;
    let _h_none_btn = make_ctrl(
        w!("BUTTON"),
        "NONE",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        390,
        96,
        52,
        28,
        ID_NONE_BTN,
        theme.font_small,
    )?;

    let h_scenes_lb = make_ctrl(
        w!("LISTBOX"),
        "",
        LBS_OWNERDRAWFIXED as u32
            | LBS_HASSTRINGS as u32
            | LBS_NOTIFY as u32
            | WS_VSCROLL.0
            | WS_TABSTOP.0,
        26,
        132,
        416,
        514,
        ID_SCENES_LB,
        theme.font_small,
    )?;
    unsafe {
        SendMessageW(h_scenes_lb, LB_SETITEMHEIGHT, WPARAM(0), LPARAM(27));
        for (i, shot) in SHOTS.iter().enumerate() {
            let label = wide(&format!("{:02} {}", i, shot.name));
            SendMessageW(h_scenes_lb, LB_ADDSTRING, WPARAM(0), LPARAM(label.as_ptr() as isize));
        }
        let orig = SetWindowLongPtrW(
            h_scenes_lb,
            GWLP_WNDPROC,
            listbox_subclass_proc as *const () as isize,
        );
        *ORIG_LB_PROC.lock().unwrap() = Some(orig);
    }
    apply_dark_theme(h_scenes_lb);

    // Right column top: Live DirectX 11 16:9 viewport + control buttons
    let h_vp = unsafe {
        CreateWindowExW(
            Default::default(),
            vp_cls,
            w!(""),
            WS_CHILD | WS_VISIBLE,
            VP_X,
            VP_Y,
            VP_W,
            VP_H,
            hwnd,
            None,
            hinst,
            None,
        )?
    };

    let _h_prev_btn = make_ctrl(
        w!("BUTTON"),
        "◀",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        782,
        448,
        38,
        28,
        ID_PREV_SCENE_BTN,
        theme.font_small,
    )?;
    let _h_next_btn = make_ctrl(
        w!("BUTTON"),
        "▶",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        824,
        448,
        38,
        28,
        ID_NEXT_SCENE_BTN,
        theme.font_small,
    )?;
    let _h_reroll_btn = make_ctrl(
        w!("BUTTON"),
        "REROLL SKIN",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        868,
        448,
        104,
        28,
        ID_REROLL_BTN,
        theme.font_small,
    )?;
    let _h_reset_btn = make_ctrl(
        w!("BUTTON"),
        "BASE",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        976,
        448,
        52,
        28,
        ID_RESET_SEED_BTN,
        theme.font_small,
    )?;
    let h_pause_btn = make_ctrl(
        w!("BUTTON"),
        "PAUSE",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        1032,
        448,
        58,
        28,
        ID_PAUSE_BTN,
        theme.font_small,
    )?;

    // Right column middle: EVE Online Installation
    let h_eve_edit = make_ctrl(
        w!("EDIT"),
        &initial.eve_path,
        ES_AUTOHSCROLL as u32 | WS_TABSTOP.0,
        480,
        524,
        412,
        28,
        ID_EVE_EDIT,
        theme.font_regular,
    )?;
    apply_dark_theme(h_eve_edit);
    let _h_browse_btn = make_ctrl(
        w!("BUTTON"),
        "BROWSE...",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        900,
        524,
        92,
        28,
        ID_BROWSE_BTN,
        theme.font_small,
    )?;
    let _h_detect_btn = make_ctrl(
        w!("BUTTON"),
        "DETECT",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        998,
        524,
        92,
        28,
        ID_DETECT_BTN,
        theme.font_small,
    )?;

    // Right column lower: Duration / FPS / Quality + 3 Photon Checkboxes
    let h_duration_cb = make_ctrl(
        w!("COMBOBOX"),
        "",
        CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32 | WS_TABSTOP.0,
        552,
        598,
        118,
        140,
        ID_DURATION_CB,
        theme.font_small,
    )?;
    for &d in &DURATIONS {
        let w = wide(&format!("{d} sec"));
        unsafe {
            SendMessageW(h_duration_cb, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
        }
    }
    let dur_sel = DURATIONS.iter().position(|&d| d == initial.length).unwrap_or(1);
    unsafe {
        SendMessageW(h_duration_cb, CB_SETITEMHEIGHT, WPARAM(usize::MAX), LPARAM(20));
        SendMessageW(h_duration_cb, CB_SETCURSEL, WPARAM(dur_sel), LPARAM(0));
    }
    apply_dark_theme(h_duration_cb);

    let h_rate_cb = make_ctrl(
        w!("COMBOBOX"),
        "",
        CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32 | WS_TABSTOP.0,
        742,
        598,
        122,
        160,
        ID_RATE_CB,
        theme.font_small,
    )?;
    for &r in &RATES {
        let lbl = if r == 0 { "Uncapped".to_string() } else { format!("{r} fps") };
        let w = wide(&lbl);
        unsafe {
            SendMessageW(h_rate_cb, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
        }
    }
    let rate_sel = RATES.iter().position(|&r| r == initial.rate).unwrap_or(2);
    unsafe {
        SendMessageW(h_rate_cb, CB_SETITEMHEIGHT, WPARAM(usize::MAX), LPARAM(20));
        SendMessageW(h_rate_cb, CB_SETCURSEL, WPARAM(rate_sel), LPARAM(0));
    }
    apply_dark_theme(h_rate_cb);

    let h_quality_cb = make_ctrl(
        w!("COMBOBOX"),
        "",
        CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32 | WS_TABSTOP.0,
        942,
        598,
        148,
        120,
        ID_QUALITY_CB,
        theme.font_small,
    )?;
    for q in QUALITY_NAMES {
        let w = wide(q);
        unsafe {
            SendMessageW(h_quality_cb, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
        }
    }
    unsafe {
        SendMessageW(h_quality_cb, CB_SETITEMHEIGHT, WPARAM(usize::MAX), LPARAM(20));
        SendMessageW(h_quality_cb, CB_SETCURSEL, WPARAM(initial.quality), LPARAM(0));
    }
    apply_dark_theme(h_quality_cb);

    let h_indep_chk = make_ctrl(
        w!("BUTTON"),
        "Per-monitor scenes",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        480,
        626,
        180,
        24,
        ID_INDEP_CHK,
        theme.font_regular,
    )?;
    let h_shuffle_chk = make_ctrl(
        w!("BUTTON"),
        "Shuffle order",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        674,
        626,
        140,
        24,
        ID_SHUFFLE_CHK,
        theme.font_regular,
    )?;
    let h_randomize_cb = make_ctrl(
        w!("BUTTON"),
        "Randomize ships & SKINs",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        832,
        626,
        258,
        24,
        ID_RANDOMIZE_CHK,
        theme.font_regular,
    )?;

    // Bottom footer buttons
    let _h_preview_btn = make_ctrl(
        w!("BUTTON"),
        "LAUNCH FULL PREVIEW",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        16,
        678,
        186,
        34,
        ID_PREVIEW_BTN,
        theme.font_bold,
    )?;
    let _h_cancel_btn = make_ctrl(
        w!("BUTTON"),
        "CANCEL",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        848,
        678,
        104,
        34,
        ID_CANCEL_BTN,
        theme.font_small,
    )?;
    let _h_save_btn = make_ctrl(
        w!("BUTTON"),
        "SAVE SETTINGS",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        960,
        678,
        144,
        34,
        ID_SAVE_BTN,
        theme.font_bold,
    )?;

    let start_scene = match initial.collection {
        3 => 25, // Shattered Throne for Fleet battles
        1 => 18, // Jita undock for Station traffic
        _ => 18, // Iconic Jita undock on first open
    };

    {
        let mut st = DialogState {
            settings: initial.clone(),
            theme,
            hwnd,
            h_vp,
            h_eve_edit,
            h_playlist_cb,
            h_scenes_lb,
            h_duration_cb,
            h_rate_cb,
            h_quality_cb,
            h_shuffle_chk,
            h_indep_chk,
            h_randomize_cb,
            h_pause_btn,
            scene_checked: [false; SCENE_COUNT],
            shuffle_val: initial.shuffle,
            indep_val: initial.independent,
            randomize_val: initial.randomize,
            eve_valid: false,
            eve_status_text: String::new(),
            eve_path_dirty: true,
            preview_idx: start_scene,
            preview_seed: 0,
            preview_paused: false,
            preview_dirty: true,
            preview_status: "INITIALIZING DIRECTX 11 PBR PREVIEW...".to_string(),
            preview_requested: false,
        };
        sync_checked_from_collection(&mut st, initial.collection);
        select_preview_scene(&mut st, start_scene);
        refresh_eve_status(&mut st);
        *STATE.lock().unwrap() = Some(st);
    }

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }

    // Background EVE install loader so dialog opens instantaneously
    let pending_install: Arc<Mutex<Option<(PathBuf, Result<EveInstall>)>>> =
        Arc::new(Mutex::new(None));
    let loading_install = Arc::new(AtomicBool::new(false));
    let mut gpu: Option<InlinePreviewGpu> = None;
    let mut last_tick = Instant::now();
    let mut last_hover_repaint = Instant::now();
    let mut msg = MSG::default();

    while !DIALOG_QUIT.load(Ordering::Relaxed) {
        while unsafe { PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() } {
            if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                DIALOG_QUIT.store(true, Ordering::SeqCst);
                break;
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if DIALOG_QUIT.load(Ordering::Relaxed) {
            break;
        }

        // Check if EVE path changed -> kick off non-blocking EveInstall::open on background thread
        let desired_root: Option<PathBuf> = {
            let mut guard = STATE.lock().unwrap();
            if let Some(st) = guard.as_mut() {
                if st.eve_path_dirty {
                    st.eve_path_dirty = false;
                    let raw = get_edit_text(st.h_eve_edit);
                    resolve_eve_cache_root(Path::new(raw.trim()))
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(root) = desired_root {
            let already_loaded = gpu.as_ref().map(|g| g.loaded_root == root).unwrap_or(false);
            if !already_loaded && !loading_install.swap(true, Ordering::SeqCst) {
                gpu = None;
                if let Ok(mut guard) = STATE.lock() {
                    if let Some(st) = guard.as_mut() {
                        st.preview_status = "LOADING EVE ONLINE ASSETS...".to_string();
                        unsafe {
                            let _ = InvalidateRect(st.h_vp, None, false);
                        }
                        invalidate_scene_header_and_info(st);
                    }
                }
                let out_slot = pending_install.clone();
                let flag = loading_install.clone();
                std::thread::spawn(move || {
                    let res = EveInstall::open(&root);
                    *out_slot.lock().unwrap() = Some((root, res));
                    flag.store(false, Ordering::SeqCst);
                });
            }
        }

        // Consume completed background EveInstall -> initialize D3D11 Studio & inline Renderer
        if let Some((root, res)) = pending_install.lock().unwrap().take() {
            match res {
                Ok(install) => {
                    match Studio::new(Arc::new(install)).and_then(|studio| {
                        let studio = Arc::new(studio);
                        let (sc, rtv) = create_swap_chain(
                            &studio.device,
                            h_vp,
                            VP_W as u32,
                            VP_H as u32,
                        )?;
                        let renderer = Renderer::new(&studio, VP_W as u32, VP_H as u32, false)?;
                        Ok(InlinePreviewGpu {
                            studio,
                            swap_chain: sc,
                            back_rtv: rtv,
                            renderer,
                            loaded_root: root,
                            active_idx: usize::MAX,
                            active_seed: 0,
                            u: 0.32,
                            dissolve: 0.0,
                            fade_in: 0.0,
                        })
                    }) {
                        Ok(ready) => {
                            gpu = Some(ready);
                            if let Ok(mut guard) = STATE.lock() {
                                if let Some(st) = guard.as_mut() {
                                    st.preview_status = "LIVE DX11 .SM_HI PBR".to_string();
                                    st.preview_dirty = true;
                                    invalidate_scene_header_and_info(st);
                                }
                            }
                        }
                        Err(e) => {
                            if let Ok(mut guard) = STATE.lock() {
                                if let Some(st) = guard.as_mut() {
                                    st.preview_status = format!("DX11 PREVIEW ERROR: {e}");
                                    unsafe {
                                        let _ = InvalidateRect(st.h_vp, None, false);
                                    }
                                    invalidate_scene_header_and_info(st);
                                }
                            }
                        }
                    }
                }
                Err(_) => {
                    if let Ok(mut guard) = STATE.lock() {
                        if let Some(st) = guard.as_mut() {
                            st.preview_status = "SELECT VALID EVE FOLDER TO PREVIEW".to_string();
                            unsafe {
                                let _ = InvalidateRect(st.h_vp, None, false);
                            }
                            invalidate_scene_header_and_info(st);
                        }
                    }
                }
            }
        }

        // Tick inline Direct3D 11 3D preview (~35 FPS)
        let now = Instant::now();
        let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.1);
        if dt >= 0.026 {
            last_tick = now;
            if let Some(g) = gpu.as_mut() {
                let (want_idx, want_seed, paused, dirty) = {
                    let mut guard = STATE.lock().unwrap();
                    if let Some(st) = guard.as_mut() {
                        let d = st.preview_dirty;
                        st.preview_dirty = false;
                        (st.preview_idx, st.preview_seed, st.preview_paused, d)
                    } else {
                        (0, 0, true, false)
                    }
                };

                if dirty || g.active_idx != want_idx || g.active_seed != want_seed {
                    if g.active_idx != usize::MAX {
                        g.renderer.swap_buffers();
                        g.dissolve = 1.0;
                    }
                    g.active_idx = want_idx;
                    g.active_seed = want_seed;
                    // Start near mid-action so battles immediately show beams & tracers!
                    g.u = 0.34;
                    let keep_keys: HashSet<String> = build_shot(want_idx, 0.34, want_seed)
                        .required_assets()
                        .into_iter()
                        .collect();
                    g.studio.assets.retain(&keep_keys);
                }

                if !paused {
                    g.u = (g.u + dt / 26.0) % 1.0;
                }
                g.fade_in = (g.fade_in + dt * 2.2).min(1.0);
                if g.dissolve > 0.0 {
                    g.dissolve = (g.dissolve - dt / 0.45).max(0.0);
                }

                let scene = build_shot(g.active_idx, g.u, g.active_seed);
                if g.renderer.render_scene(&g.studio, &scene, false).is_ok() {
                    let x = g.dissolve;
                    let mix = x * x * (3.0 - 2.0 * x);
                    g.renderer.present(
                        &g.studio,
                        &g.back_rtv,
                        VP_W as u32,
                        VP_H as u32,
                        mix,
                        g.fade_in,
                    );
                    unsafe {
                        let _ = g.swap_chain.Present(0, DXGI_PRESENT(0));
                    }
                }
            }
        }

        // Subtle periodic hover repaint for owner-drawn buttons (every 90ms)
        if now.duration_since(last_hover_repaint) >= Duration::from_millis(90) {
            last_hover_repaint = now;
            let mut pt = POINT::default();
            let mut wrc = RECT::default();
            unsafe {
                if GetCursorPos(&mut pt).is_ok()
                    && GetWindowRect(hwnd, &mut wrc).is_ok()
                    && pt.x >= wrc.left
                    && pt.x < wrc.right
                    && pt.y >= wrc.top
                    && pt.y < wrc.bottom
                {
                    let _ = ScreenToClient(hwnd, &mut pt);
                    if pt.y > 440 || (pt.x > 330 && pt.x < 450 && pt.y < 130) {
                        for id in [
                            ID_SAVE_BTN,
                            ID_CANCEL_BTN,
                            ID_PREVIEW_BTN,
                            ID_REROLL_BTN,
                            ID_PREV_SCENE_BTN,
                            ID_NEXT_SCENE_BTN,
                            ID_RESET_SEED_BTN,
                            ID_PAUSE_BTN,
                            ID_BROWSE_BTN,
                            ID_DETECT_BTN,
                            ID_ALL_BTN,
                            ID_NONE_BTN,
                        ] {
                            if let Ok(ch) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, id) {
                                let _ = InvalidateRect(ch, None, false);
                            }
                        }
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(6));
    }

    // Release inline D3D11 resources before optionally launching full preview
    drop(gpu);

    let launch = {
        let mut guard = STATE.lock().unwrap();
        guard.take().and_then(|st| {
            if st.preview_requested {
                Some((st.settings, st.preview_idx, st.preview_seed))
            } else {
                None
            }
        })
    };

    if let Some((preview_settings, start_idx, seed)) = launch {
        let mut order: Vec<usize> = (0..SHOTS.len()).collect();
        order.rotate_left(start_idx % SHOTS.len());
        let seed_override = if seed != 0 { Some(seed) } else { None };
        if let Err(e) = run(&preview_settings, RunMode::Windowed, Some(order), seed_override) {
            show_error_box("EVE Screensaver Preview", &format!("{e:#}"));
        }
    }

    Ok(())
}
