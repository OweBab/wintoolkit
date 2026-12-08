use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;

use crate::module::{status_bar, ToolModule};

#[derive(Debug, Clone, Copy)]
enum HotkeyEvent {
    ToggleAlwaysOnTop,
    PickColor,
}

pub struct QuickUtilsModule {
    always_on_top_enabled: bool,
    picked_color: [u8; 3],
    status: String,
    hotkey_rx: Option<Receiver<HotkeyEvent>>,
    hotkey_running: Arc<AtomicBool>,
    last_pick_msg: String,
}

impl QuickUtilsModule {
    pub fn new() -> Self {
        Self {
            always_on_top_enabled: false,
            picked_color: [64, 160, 255],
            status: "Ready. Use buttons below, or enable global hotkeys.".into(),
            hotkey_rx: None,
            hotkey_running: Arc::new(AtomicBool::new(false)),
            last_pick_msg: String::new(),
        }
    }

    fn start_hotkeys(&mut self) {
        if self.hotkey_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.hotkey_rx = Some(rx);
        self.hotkey_running.store(true, Ordering::Relaxed);
        let running = self.hotkey_running.clone();

        #[cfg(windows)]
        {
            thread::spawn(move || unsafe {
                use windows::Win32::UI::Input::KeyboardAndMouse::{
                    RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_WIN,
                };
                use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};
                // Register Win+Ctrl+T (id 1) and Win+Ctrl+C (id 2)
                let _ = RegisterHotKey(None, 1, MOD_WIN | MOD_CONTROL, u32::from(b'T'));
                let _ = RegisterHotKey(None, 2, MOD_WIN | MOD_CONTROL, u32::from(b'C'));
                let mut msg = MSG::default();
                while running.load(Ordering::Relaxed) {
                    let r = GetMessageW(&mut msg, None, 0, 0);
                    if r.0 <= 0 {
                        break;
                    }
                    if msg.message == WM_HOTKEY {
                        match msg.wParam.0 {
                            1 => {
                                let _ = tx.send(HotkeyEvent::ToggleAlwaysOnTop);
                            }
                            2 => {
                                let _ = tx.send(HotkeyEvent::PickColor);
                            }
                            _ => {}
                        }
                    }
                }
                let _ = UnregisterHotKey(None, 1);
                let _ = UnregisterHotKey(None, 2);
            });
            self.status =
                "Global hotkeys registered: Win+Ctrl+T (always-on-top), Win+Ctrl+C (pick color)."
                    .into();
        }

        #[cfg(not(windows))]
        {
            let _ = tx;
            let _ = running;
            self.status = "Global hotkeys are only supported on Windows.".into();
        }
    }

    fn poll_hotkeys(&mut self) {
        let mut events = Vec::new();
        if let Some(rx) = &self.hotkey_rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            match ev {
                HotkeyEvent::ToggleAlwaysOnTop => {
                    self.toggle_foreground_always_on_top();
                }
                HotkeyEvent::PickColor => {
                    self.pick_color_under_cursor();
                }
            }
        }
    }

    fn toggle_foreground_always_on_top(&mut self) {
        #[cfg(windows)]
        {
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{
                    GetForegroundWindow, GetWindowLongW, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST,
                    HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, WS_EX_TOPMOST,
                };
                let hwnd = GetForegroundWindow();
                if hwnd.0 == std::ptr::null_mut() {
                    self.status = "No foreground window found.".into();
                    return;
                }
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                let is_top = (ex & WS_EX_TOPMOST.0) != 0;
                let flag = if is_top { HWND_NOTOPMOST } else { HWND_TOPMOST };
                let _ = SetWindowPos(hwnd, flag, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                self.always_on_top_enabled = !is_top;
                self.status = if is_top {
                    "Foreground window: always-on-top disabled.".into()
                } else {
                    "Foreground window: always-on-top enabled.".into()
                };
            }
        }
        #[cfg(not(windows))]
        {
            self.status = "Always-on-top is only supported on Windows.".into();
        }
    }

    fn pick_color_under_cursor(&mut self) {
        #[cfg(windows)]
        {
            unsafe {
                use windows::Win32::Foundation::POINT;
                use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
                use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_err() {
                    self.status = "Could not get cursor position.".into();
                    return;
                }
                let hdc = GetDC(None);
                if hdc.0 == std::ptr::null_mut() {
                    self.status = "Could not get screen DC.".into();
                    return;
                }
                let pixel = GetPixel(hdc, pt.x, pt.y);
                let _ = ReleaseDC(None, hdc);
                // COLORREF is 0x00bbggrr
                let v = pixel.0;
                let r = (v & 0x00FF) as u8;
                let g = ((v >> 8) & 0x00FF) as u8;
                let b = ((v >> 16) & 0x00FF) as u8;
                self.picked_color = [r, g, b];
                let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
                self.last_pick_msg = format!("Picked {hex} at ({}, {})", pt.x, pt.y);
                self.status = self.last_pick_msg.clone();
                // Copy to clipboard (best effort)
                let _ = copy_text_to_clipboard(&hex);
            }
        }
        #[cfg(not(windows))]
        {
            self.status = "Color picker is only supported on Windows.".into();
        }
    }
}

impl ToolModule for QuickUtilsModule {
    fn id(&self) -> &'static str {
        "quick_utils"
    }
    fn name(&self) -> &'static str {
        "Quick Utilities"
    }
    fn icon(&self) -> &'static str {
        "⚡"
    }
    fn description(&self) -> &'static str {
        "Always-on-top toggle and screen color picker."
    }

    fn is_background(&self) -> bool {
        true
    }

    fn background_tick(&mut self, _ctx: &egui::Context) {
        self.poll_hotkeys();
    }

    fn show(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.poll_hotkeys();
        // Repaint periodically so hotkey-triggered updates show up.
        ctx.request_repaint_after(std::time::Duration::from_millis(250));

        ui.label("Lightweight desktop helpers.");
        ui.add_space(8.0);

        ui.group(|ui| {
            ui.label(egui::RichText::new("Always on Top").strong());
            ui.label("Toggles the currently focused window (useful when you alt-tab to a target window first).");
            ui.horizontal(|ui| {
                if ui.button("Toggle foreground always-on-top").clicked() {
                    self.toggle_foreground_always_on_top();
                }
                ui.label(if self.always_on_top_enabled { "Last target: ON" } else { "Last target: OFF" });
            });
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Screen Color Picker").strong());
            ui.horizontal(|ui| {
                if ui.button("Pick color under cursor").clicked() {
                    self.pick_color_under_cursor();
                }
                let color = egui::Color32::from_rgb(
                    self.picked_color[0],
                    self.picked_color[1],
                    self.picked_color[2],
                );
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(44.0, 22.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 4.0, color);
                ui.painter()
                    .rect_stroke(rect, 4.0, ui.visuals().widgets.noninteractive.bg_stroke);
                let hex = format!(
                    "#{:02X}{:02X}{:02X}",
                    self.picked_color[0], self.picked_color[1], self.picked_color[2]
                );
                ui.monospace(&hex);
                if ui.small_button("Copy hex").clicked() {
                    match copy_text_to_clipboard(&hex) {
                        Ok(()) => self.status = format!("Copied {hex} to clipboard."),
                        Err(e) => self.status = format!("Clipboard copy failed: {e}"),
                    }
                }
            });
            if !self.last_pick_msg.is_empty() {
                ui.label(egui::RichText::new(&self.last_pick_msg).small());
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Global hotkeys").strong());
            ui.label("Registers system-wide hotkeys (Windows only).");
            ui.horizontal(|ui| {
                if ui.button("Enable hotkeys").clicked() {
                    self.start_hotkeys();
                }
                ui.label("Win+Ctrl+T = toggle always-on-top, Win+Ctrl+C = pick color");
            });
        });

        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(&self.status)
                .small()
                .color(ui.visuals().weak_text_color()),
        );

        status_bar(
            ui,
            "Hotkeys are event-driven (GetMessage loop). No polling when idle.",
        );
    }
}

#[cfg(windows)]
fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    unsafe {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows::Win32::System::Memory::{
            GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
        };

        const CF_UNICODETEXT: u32 = 13;

        OpenClipboard(None).map_err(|e| e.to_string())?;
        let _ = EmptyClipboard();

        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|e| e.to_string())?;
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return Err("GlobalLock failed".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr, bytes);
        let _ = GlobalUnlock(hmem);
        let handle = HANDLE(hmem.0 as _);
        let _ = SetClipboardData(CF_UNICODETEXT, handle);
        let _ = CloseClipboard();
        Ok(())
    }
}

#[cfg(not(windows))]
fn copy_text_to_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard copy not implemented on this platform".into())
}
