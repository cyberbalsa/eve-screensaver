use anyhow::Result;
use std::path::Path;
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, CreateFontW, DEFAULT_CHARSET, DEFAULT_PITCH, DEFAULT_QUALITY, FF_SWISS,
    FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST, CS_HREDRAW,
    CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL,
    GetMessageW, GetWindowTextLengthW, GetWindowTextW, IDC_ARROW, LB_ADDSTRING, LB_GETSEL,
    LB_SETSEL, LB_SETTOPINDEX, LBN_SELCHANGE, LBS_MULTIPLESEL, LBS_NOTIFY, LoadCursorW, MSG,
    PostQuitMessage,
    RegisterClassW, SW_SHOW, SendMessageW, SetWindowTextW, ShowWindow, TranslateMessage,
    WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_EX_CLIENTEDGE, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{PCWSTR, w};

use crate::eve::EveInstall;
use crate::scenes::shots::SHOTS;
use crate::settings::{
    DURATIONS, PLAYLIST_CUSTOM_INDEX, PLAYLIST_NAMES, QUALITY_NAMES, RATES, Settings,
    detect_eve_install, playlist_collection, resolve_eve_cache_root,
};
use crate::win::{RunMode, enable_dpi_awareness, run, show_error_box};

const ID_EVE_EDIT: i32 = 101;
const ID_BROWSE_BTN: i32 = 102;
const ID_DETECT_BTN: i32 = 103;
const ID_STATUS_LBL: i32 = 104;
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

struct DialogState {
    settings: Settings,
    h_eve_edit: HWND,
    h_status_lbl: HWND,
    h_playlist_cb: HWND,
    h_scenes_lb: HWND,
    h_duration_cb: HWND,
    h_rate_cb: HWND,
    h_quality_cb: HWND,
    h_shuffle_chk: HWND,
    h_indep_chk: HWND,
    h_randomize_cb: HWND,
    preview_requested: bool,
}

unsafe impl Send for DialogState {}

static STATE: Mutex<Option<DialogState>> = Mutex::new(None);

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

fn update_status_label(st: &DialogState) {
    let path_str = get_edit_text(st.h_eve_edit);
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        set_text(
            st.h_status_lbl,
            "No EVE Online folder selected. Click Browse or Auto-Detect.",
        );
        return;
    }
    if let Some(root) = resolve_eve_cache_root(Path::new(trimmed)) {
        match EveInstall::open(&root) {
            Ok(inst) => set_text(
                st.h_status_lbl,
                &format!(
                    "Valid EVE Online install detected ({} resources in {})",
                    inst.len(),
                    root.display()
                ),
            ),
            Err(e) => set_text(st.h_status_lbl, &format!("EVE folder error: {e}")),
        }
    } else {
        set_text(
            st.h_status_lbl,
            "Not a valid EVE SharedCache folder (needs ResFiles\\ and tq\\resfileindex.txt).",
        );
    }
}

fn sync_listbox_from_collection(st: &DialogState, collection: usize) {
    unsafe {
        SendMessageW(st.h_scenes_lb, LB_SETSEL, WPARAM(0), LPARAM(-1));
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
            if idx < SHOTS.len() {
                SendMessageW(st.h_scenes_lb, LB_SETSEL, WPARAM(1), LPARAM(idx as isize));
                first_selected = Some(match first_selected {
                    Some(cur) => cur.min(idx),
                    None => idx,
                });
            }
        }
        if let Some(top) = first_selected {
            SendMessageW(st.h_scenes_lb, LB_SETTOPINDEX, WPARAM(top), LPARAM(0));
        }
    }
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
        s.shuffle = SendMessageW(st.h_shuffle_chk, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 != 0;
        s.independent = SendMessageW(st.h_indep_chk, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 != 0;
        s.randomize = SendMessageW(st.h_randomize_cb, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 != 0;

        if s.collection == PLAYLIST_CUSTOM_INDEX {
            let mut sel = Vec::new();
            for i in 0..SHOTS.len() {
                if SendMessageW(st.h_scenes_lb, LB_GETSEL, WPARAM(i), LPARAM(0)).0 > 0 {
                    sel.push(i);
                }
            }
            s.selected = if sel.is_empty() { None } else { Some(sel) };
        } else {
            s.selected = None;
        }
    }
    s.validate()
}

unsafe extern "system" fn cfg_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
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
                                update_status_label(st2);
                            }
                        }
                        return LRESULT(0);
                    }
                    (ID_DETECT_BTN, BN_CLICKED) => {
                        if let Some(found) = detect_eve_install() {
                            set_text(st.h_eve_edit, &found);
                        }
                        update_status_label(st);
                    }
                    (ID_PLAYLIST_CB, CBN_SELCHANGE) => {
                        let sel = unsafe {
                            SendMessageW(st.h_playlist_cb, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0
                                as usize
                        };
                        sync_listbox_from_collection(st, sel);
                    }
                    (ID_SCENES_LB, LBN_SELCHANGE) => {
                        unsafe {
                            SendMessageW(
                                st.h_playlist_cb,
                                CB_SETCURSEL,
                                WPARAM(PLAYLIST_CUSTOM_INDEX),
                                LPARAM(0),
                            );
                        }
                    }
                    (ID_PREVIEW_BTN, BN_CLICKED) => {
                        st.settings = collect_settings_from_ui(st);
                        st.preview_requested = true;
                        unsafe { let _ = DestroyWindow(hwnd); }
                    }
                    (ID_SAVE_BTN, BN_CLICKED) => {
                        let new_s = collect_settings_from_ui(st);
                        if let Err(e) = new_s.save() {
                            drop(guard);
                            show_error_box("EVE Screensaver Settings", &format!("Failed to save settings: {e}"));
                            return LRESULT(0);
                        }
                        st.settings = new_s;
                        unsafe { let _ = DestroyWindow(hwnd); }
                    }
                    (ID_CANCEL_BTN, BN_CLICKED) => {
                        unsafe { let _ = DestroyWindow(hwnd); }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe { let _ = DestroyWindow(hwnd); }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn show_settings_dialog() -> Result<()> {
    enable_dpi_awareness();
    let initial = Settings::load();

    let hinst = unsafe { GetModuleHandleW(None)? };
    let cls = w!("EveScreensaverConfigDialog");
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(cfg_wnd_proc),
        hInstance: hinst.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as *mut _),
        lpszClassName: cls,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let font_regular = unsafe {
        CreateFontW(
            -14,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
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
    let font_bold = unsafe {
        CreateFontW(
            -15,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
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

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            cls,
            w!("EVE Screensaver Settings"),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            240,
            140,
            600,
            664,
            None,
            None,
            hinst,
            None,
        )?
    };

    let make_ctrl = |class: PCWSTR,
                     text: &str,
                     style: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE,
                     ex: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
                     x: i32,
                     y: i32,
                     w: i32,
                     h: i32,
                     id: i32,
                     font: HFONT|
     -> Result<HWND> {
        let wt = wide(text);
        let c = unsafe {
            CreateWindowExW(
                ex,
                class,
                PCWSTR(wt.as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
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
        set_font(c, font);
        Ok(c)
    };

    // EVE Online Installation Folder section
    make_ctrl(w!("STATIC"), "EVE Online Installation Folder (models, PBR shaders & textures are read directly from here):", Default::default(), Default::default(), 16, 14, 550, 20, 0, font_bold)?;
    let h_eve_edit = make_ctrl(w!("EDIT"), &initial.eve_path, WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32), WS_EX_CLIENTEDGE, 16, 38, 378, 26, ID_EVE_EDIT, font_regular)?;
    make_ctrl(w!("BUTTON"), "Browse...", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32), Default::default(), 402, 37, 80, 28, ID_BROWSE_BTN, font_regular)?;
    make_ctrl(w!("BUTTON"), "Auto-Detect", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32), Default::default(), 488, 37, 86, 28, ID_DETECT_BTN, font_regular)?;
    let h_status_lbl = make_ctrl(w!("STATIC"), "", Default::default(), Default::default(), 16, 70, 558, 20, ID_STATUS_LBL, font_regular)?;

    // Playlist & Scenes
    make_ctrl(w!("STATIC"), "Playlist:", Default::default(), Default::default(), 16, 102, 80, 20, 0, font_bold)?;
    let h_playlist_cb = make_ctrl(w!("COMBOBOX"), "", WS_TABSTOP | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(CBS_DROPDOWNLIST as u32), Default::default(), 100, 99, 220, 185, ID_PLAYLIST_CB, font_regular)?;
    for name in PLAYLIST_NAMES {
        let wn = wide(name);
        unsafe { SendMessageW(h_playlist_cb, CB_ADDSTRING, WPARAM(0), LPARAM(wn.as_ptr() as isize)); }
    }
    unsafe { SendMessageW(h_playlist_cb, CB_SETCURSEL, WPARAM(initial.collection), LPARAM(0)); }

    let scenes_lbl = format!(
        "EVE Online Scenes ({} total — scroll & click scenes to customize):",
        SHOTS.len()
    );
    make_ctrl(w!("STATIC"), &scenes_lbl, Default::default(), Default::default(), 16, 134, 558, 20, 0, font_regular)?;
    let h_scenes_lb = make_ctrl(
        w!("LISTBOX"),
        "",
        WS_TABSTOP | WS_BORDER | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE((LBS_MULTIPLESEL | LBS_NOTIFY) as u32),
        WS_EX_CLIENTEDGE,
        16,
        156,
        558,
        266,
        ID_SCENES_LB,
        font_regular,
    )?;
    for (idx, shot) in SHOTS.iter().enumerate() {
        let line = wide(&format!("{:02}.  {}  —  {}", idx + 1, shot.name, shot.region));
        unsafe { SendMessageW(h_scenes_lb, LB_ADDSTRING, WPARAM(0), LPARAM(line.as_ptr() as isize)); }
    }

    // Playback controls row
    make_ctrl(w!("STATIC"), "Scene length:", Default::default(), Default::default(), 16, 438, 92, 20, 0, font_regular)?;
    let h_duration_cb = make_ctrl(w!("COMBOBOX"), "", WS_TABSTOP | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(CBS_DROPDOWNLIST as u32), Default::default(), 110, 435, 90, 140, ID_DURATION_CB, font_regular)?;
    for d in DURATIONS {
        let ws = wide(&format!("{d}s"));
        unsafe { SendMessageW(h_duration_cb, CB_ADDSTRING, WPARAM(0), LPARAM(ws.as_ptr() as isize)); }
    }
    let dur_sel = DURATIONS.iter().position(|&d| d == initial.length).unwrap_or(1);
    unsafe { SendMessageW(h_duration_cb, CB_SETCURSEL, WPARAM(dur_sel), LPARAM(0)); }

    make_ctrl(w!("STATIC"), "Frame rate:", Default::default(), Default::default(), 218, 438, 80, 20, 0, font_regular)?;
    let h_rate_cb = make_ctrl(w!("COMBOBOX"), "", WS_TABSTOP | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(CBS_DROPDOWNLIST as u32), Default::default(), 296, 435, 118, 160, ID_RATE_CB, font_regular)?;
    for r in RATES {
        let ws = wide(&if r == 0 { "Display refresh".to_string() } else { format!("{r} FPS") });
        unsafe { SendMessageW(h_rate_cb, CB_ADDSTRING, WPARAM(0), LPARAM(ws.as_ptr() as isize)); }
    }
    let rate_sel = RATES.iter().position(|&r| r == initial.rate).unwrap_or(2);
    unsafe { SendMessageW(h_rate_cb, CB_SETCURSEL, WPARAM(rate_sel), LPARAM(0)); }

    make_ctrl(w!("STATIC"), "Quality:", Default::default(), Default::default(), 16, 474, 92, 20, 0, font_regular)?;
    let h_quality_cb = make_ctrl(w!("COMBOBOX"), "", WS_TABSTOP | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(CBS_DROPDOWNLIST as u32), Default::default(), 110, 471, 150, 140, ID_QUALITY_CB, font_regular)?;
    for q in QUALITY_NAMES {
        let ws = wide(q);
        unsafe { SendMessageW(h_quality_cb, CB_ADDSTRING, WPARAM(0), LPARAM(ws.as_ptr() as isize)); }
    }
    unsafe { SendMessageW(h_quality_cb, CB_SETCURSEL, WPARAM(initial.quality), LPARAM(0)); }

    let h_shuffle_chk = make_ctrl(w!("BUTTON"), "Shuffle scene order", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32), Default::default(), 16, 510, 220, 22, ID_SHUFFLE_CHK, font_regular)?;
    let h_indep_chk = make_ctrl(w!("BUTTON"), "Different scene on each monitor", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32), Default::default(), 260, 510, 290, 22, ID_INDEP_CHK, font_regular)?;
    let h_randomize_cb = make_ctrl(w!("BUTTON"), "Randomize ships & SKINs", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32), Default::default(), 16, 536, 260, 22, ID_RANDOMIZE_CHK, font_regular)?;
    unsafe {
        SendMessageW(h_shuffle_chk, BM_SETCHECK, WPARAM(usize::from(initial.shuffle)), LPARAM(0));
        SendMessageW(h_indep_chk, BM_SETCHECK, WPARAM(usize::from(initial.independent)), LPARAM(0));
        SendMessageW(h_randomize_cb, BM_SETCHECK, WPARAM(usize::from(initial.randomize)), LPARAM(0));
    }

    // Bottom buttons
    make_ctrl(w!("BUTTON"), "Preview", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32), Default::default(), 16, 576, 100, 30, ID_PREVIEW_BTN, font_regular)?;
    make_ctrl(w!("BUTTON"), "Save", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_DEFPUSHBUTTON as u32), Default::default(), 374, 576, 95, 30, ID_SAVE_BTN, font_bold)?;
    make_ctrl(w!("BUTTON"), "Cancel", WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32), Default::default(), 479, 576, 95, 30, ID_CANCEL_BTN, font_regular)?;

    {
        let st = DialogState {
            settings: initial.clone(),
            h_eve_edit,
            h_status_lbl,
            h_playlist_cb,
            h_scenes_lb,
            h_duration_cb,
            h_rate_cb,
            h_quality_cb,
            h_shuffle_chk,
            h_indep_chk,
            h_randomize_cb,
            preview_requested: false,
        };
        sync_listbox_from_collection(&st, initial.collection);
        update_status_label(&st);
        *STATE.lock().unwrap() = Some(st);
    }

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    let preview = {
        let mut guard = STATE.lock().unwrap();
        guard.take().and_then(|st| {
            if st.preview_requested {
                Some(st.settings)
            } else {
                None
            }
        })
    };

    if let Some(preview_settings) = preview {
        if let Err(e) = run(&preview_settings, RunMode::Windowed, None, None) {
            show_error_box("EVE Screensaver Preview", &format!("{e:#}"));
        }
    }

    Ok(())
}
