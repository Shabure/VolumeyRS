#![windows_subsystem = "windows"]

mod agc;
mod audio;
mod config;
mod gdiplus;
mod icons;
mod settings_ui;
mod theme;
mod ui;

use std::ffi::c_void;
use std::io::Write;
use std::ptr;

const ERROR_ALREADY_EXISTS: u32 = 183;
const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const WM_SHOW_MIXER: u32 = 0x8002;

#[link(name = "kernel32")]
extern "system" {
    fn SetDefaultDllDirectories(flags: u32) -> i32;
    fn CreateMutexW(attrs: *mut c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
    fn CloseHandle(h: *mut c_void) -> i32;
    fn AttachConsole(pid: u32) -> i32;
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn GetFileType(h: *mut c_void) -> u32;
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(cls: *const u16, title: *const u16) -> *mut c_void;
    fn PostMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
}

fn ensure_stdout_attached() {
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if h.is_null() || GetFileType(h) == 0 {
            let _ = AttachConsole(u32::MAX);
        }
    }
}

fn safe_out(s: &str) {
    let mut o = std::io::stdout();
    let _ = writeln!(o, "{s}");
    let _ = o.flush();
}

fn safe_err(s: &str) {
    let mut e = std::io::stderr();
    let _ = writeln!(e, "{s}");
    let _ = e.flush();
}

fn main() {
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let mut start_minimized = false;
    let mut args = Vec::with_capacity(raw_args.len());
    for a in raw_args {
        if a.eq_ignore_ascii_case("-minimized") || a.eq_ignore_ascii_case("--minimized") {
            start_minimized = true;
        } else {
            args.push(a);
        }
    }
    if !args.is_empty() {
        ensure_stdout_attached();
        match args[0].as_str() {
            "-h" | "--help" => {
                safe_out("Usage: volumey-rs [--minimized|--version|--help|--render-preview <light.bmp> <dark.bmp>|--list-devices|--list-mics|--list-sessions|--cycle-device|--set-device <id>|--smoke-ms <ms>]");
                return;
            }
            "--version" => {
                safe_out(&format!("volumey-rs {} (Fluent Light/Dark + Settings UI)", env!("CARGO_PKG_VERSION")));
                return;
            }
            "--render-preview" => {
                if args.len() < 3 {
                    safe_err("[ERROR] Usage: --render-preview <light.bmp> <dark.bmp>");
                    std::process::exit(1);
                }
                if let Err(e) = ui::render_preview_bmp(&args[1], false) {
                    safe_err(&format!("[ERROR] light preview: {e}"));
                    gdiplus::shutdown_gdiplus();
                    std::process::exit(1);
                }
                if let Err(e) = ui::render_preview_bmp(&args[2], true) {
                    safe_err(&format!("[ERROR] dark preview: {e}"));
                    gdiplus::shutdown_gdiplus();
                    std::process::exit(1);
                }
                gdiplus::shutdown_gdiplus();
                safe_out(&format!("[OK] Rendered previews: {} | {}", args[1], args[2]));
                return;
            }
            "--list-devices" => {
                if let Err(e) = audio::init_com() {
                    safe_err(&format!("[ERROR] COM init 0x{e:08X}"));
                    std::process::exit(1);
                }
                match audio::list_playback_devices() {
                    Ok(devs) => {
                        for d in devs {
                            let mark = if d.is_default { "*" } else { " " };
                            let m = if d.muted { " [MUTED]" } else { "" };
                            safe_out(&format!("[{mark}] {} | {} | {}%{m}", d.id, d.name, d.volume));
                        }
                    }
                    Err(e) => {
                        safe_err(&format!("[ERROR] list_playback_devices 0x{e:08X}"));
                        audio::cleanup_com_thread();
                        std::process::exit(1);
                    }
                }
                audio::cleanup_com_thread();
                return;
            }
            "--list-mics" => {
                if let Err(e) = audio::init_com() {
                    safe_err(&format!("[ERROR] COM init 0x{e:08X}"));
                    std::process::exit(1);
                }
                match audio::list_capture_devices() {
                    Ok(devs) => {
                        for d in devs {
                            let mark = if d.is_default { "*" } else { " " };
                            let m = if d.muted { " [MUTED]" } else { "" };
                            safe_out(&format!("[{mark}] {} | {} | {}%{m}", d.id, d.name, d.volume));
                        }
                    }
                    Err(e) => {
                        safe_err(&format!("[ERROR] list_capture_devices 0x{e:08X}"));
                        audio::cleanup_com_thread();
                        std::process::exit(1);
                    }
                }
                audio::cleanup_com_thread();
                return;
            }
            "--list-sessions" => {
                if let Err(e) = audio::init_com() {
                    safe_err(&format!("[ERROR] COM init 0x{e:08X}"));
                    std::process::exit(1);
                }
                let cfg = config::load_config(&config::ini_path_readonly());
                match audio::list_sessions(None, &cfg) {
                    Ok(items) => {
                        for s in items {
                            let st = if s.active { "ACTIVE" } else { "idle" };
                            let m = if s.muted { " [MUTED]" } else { "" };
                            safe_out(&format!("[{st}] {} | {}%{m} | {}", s.display_name, s.volume, s.key));
                        }
                    }
                    Err(e) => {
                        safe_err(&format!("[ERROR] list_sessions 0x{e:08X}"));
                        audio::cleanup_com_thread();
                        std::process::exit(1);
                    }
                }
                audio::cleanup_com_thread();
                return;
            }
            "--cycle-device" => {
                if let Err(e) = audio::init_com() {
                    safe_err(&format!("[ERROR] COM init 0x{e:08X}"));
                    std::process::exit(1);
                }
                let cfg = config::load_config(&config::ini_path_readonly());
                match audio::cycle_device_with_mic(&cfg.cycle_devices, &cfg.device_mics) {
                    Ok((d, mic_res)) => {
                        let extra = match mic_res {
                            audio::MicSyncResult::Switched(m) => format!(" | mic={m}"),
                            audio::MicSyncResult::OfflineOrFailed { mic_name, .. } => {
                                format!(" | mic_offline={mic_name}")
                            }
                            _ => String::new(),
                        };
                        safe_out(&format!("[OK] Switched default device to: {} ({}){extra}", d.name, d.id));
                    }
                    Err(e) => {
                        safe_err(&format!("[ERROR] {e}"));
                        audio::cleanup_com_thread();
                        std::process::exit(1);
                    }
                }
                audio::cleanup_com_thread();
                return;
            }
            "--set-device" => {
                if args.len() < 2 {
                    safe_err("[ERROR] --set-device requires device id");
                    std::process::exit(1);
                }
                if let Err(e) = audio::init_com() {
                    safe_err(&format!("[ERROR] COM init 0x{e:08X}"));
                    std::process::exit(1);
                }
                let cfg = config::load_config(&config::ini_path_readonly());
                match audio::switch_output_and_linked_mic(&args[1], &cfg.device_mics) {
                    Ok(mic_res) => {
                        let extra = match mic_res {
                            audio::MicSyncResult::Switched(m) => format!(" | mic={m}"),
                            audio::MicSyncResult::OfflineOrFailed { mic_name, .. } => {
                                format!(" | mic_offline={mic_name}")
                            }
                            _ => String::new(),
                        };
                        safe_out(&format!("[OK] Default device set to {}{extra}", args[1]));
                    }
                    Err(e) => {
                        safe_err(&format!("[ERROR] SetDefaultEndpoint 0x{e:08X}"));
                        audio::cleanup_com_thread();
                        std::process::exit(1);
                    }
                }
                audio::cleanup_com_thread();
                return;
            }
            "--smoke-ms" => {
                let ms: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(250);
                let cfg = config::load_config(&config::ini_path_readonly());
                let code = ui::run_tray(cfg, Some(ms), false);
                std::process::exit(code);
            }
            other => {
                safe_err(&format!("Unknown arg: {other}"));
                safe_err("Usage: volumey-rs [--minimized|--version|--help|--render-preview <light.bmp> <dark.bmp>|--list-devices|--list-mics|--list-sessions|--cycle-device|--set-device <id>|--smoke-ms <ms>]");
                std::process::exit(1);
            }
        }
    }

    let mutex_name: Vec<u16> = "Local\\VolumeyRS_SingleInstance_v1"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let h_mutex = unsafe { CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr()) };
    if h_mutex.is_null() {
        safe_err("[ERROR] CreateMutexW failed");
        std::process::exit(1);
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !start_minimized {
            let cls: Vec<u16> = "VolumeyRSTrayClass"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let existing = unsafe { FindWindowW(cls.as_ptr(), ptr::null()) };
            if !existing.is_null() {
                unsafe { PostMessageW(existing, WM_SHOW_MIXER, 0, 0) };
            }
        }
        unsafe { CloseHandle(h_mutex) };
        return;
    }

    let ini_path = config::ini_path_next_to_exe();
    let is_first_run = !ini_path.is_file();
    let cfg = config::load_config(&ini_path);
    if is_first_run {
        let _ = config::save_config(&ini_path, &cfg);
    }
    let code = ui::run_tray(cfg, None, is_first_run && !start_minimized);
    unsafe { CloseHandle(h_mutex) };
    std::process::exit(code);
}
