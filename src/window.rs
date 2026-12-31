use std::cell::{Cell, RefCell};

use crate::{
    animation::{Frame, WalkCycle},
    behavior::Behavior,
    memory::{Memory, Profile},
    menu::{self, Command},
    placement::WorkArea,
    profile_dialog, sprite,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::*, SystemInformation::GetTickCount},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{Error, Result, w},
};

const BLINK_TIMER: usize = 1;
const WALK_TIMER: usize = 2;
const SAVE_TIMER: usize = 3;
const WM_RECALL_PET: u32 = WM_APP + 1;
const PET_CLASS: windows::core::PCWSTR = w!("ChimpunkyPopGhostWindow");
const PET_TITLE: windows::core::PCWSTR = w!("ChimpunkyPop");
const TRANSPARENT: COLORREF = COLORREF(0x00FF00FF);

thread_local! {
    static BRAIN: RefCell<Behavior> = const { RefCell::new(Behavior::new()) };
    static WALK_CYCLE: Cell<WalkCycle> = const { Cell::new(WalkCycle::new()) };
    static FRAME: Cell<Frame> = const { Cell::new(Frame::Idle) };
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
    static MEMORY: RefCell<Option<Memory>> = const { RefCell::new(None) };
    static SAVE_WARNING: Cell<bool> = const { Cell::new(false) };
    static RECHECK: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

fn memory_error(error: std::io::Error) -> Error {
    Error::new(
        E_FAIL,
        format!("Perfil en %LOCALAPPDATA%\\ChimpunkyPop\\profile.txt\n{error}"),
    )
}

fn save(change: impl FnOnce(&mut Profile)) {
    let result = MEMORY.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(memory) = slot.as_mut() else {
            return Ok(());
        };
        change(&mut memory.pet);
        memory.save()
    });
    // Retry on the next checkpoint, without opening a new warning every minute.
    match result {
        Ok(()) => SAVE_WARNING.set(false),
        Err(e) if !SAVE_WARNING.replace(true) => show_error(&memory_error(e)),
        Err(_) => {}
    }
}

fn work_area(anchor: Option<&RECT>) -> WorkArea {
    // SAFETY: All pointers refer to local values for the duration of each call.
    unsafe {
        let monitor = if let Some(rect) = anchor {
            MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST)
        } else {
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST)
        };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let area = if GetMonitorInfoW(monitor, &mut info).as_bool() {
            info.rcWork
        } else {
            RECT {
                right: GetSystemMetrics(SM_CXSCREEN),
                bottom: GetSystemMetrics(SM_CYSCREEN),
                ..Default::default()
            }
        };
        WorkArea {
            left: area.left,
            top: area.top,
            right: area.right,
            bottom: area.bottom,
        }
    }
}

// SAFETY: Called on the UI thread for our live overlay, never the editor.
unsafe fn show_pet(hwnd: HWND, (x, y): (i32, i32)) -> Result<()> {
    unsafe {
        if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            sprite::WIDTH,
            sprite::HEIGHT,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )?;
        RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW).ok()
    }
}

// SAFETY: Called on the UI thread. A modal loop may have destroyed the window.
unsafe fn bring_back(hwnd: HWND, anchor: Option<RECT>) -> Result<()> {
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return Ok(());
        }
        let point = work_area(anchor.as_ref()).position(anchor.map(|r| (r.left, r.top)));
        update_pet(hwnd, |brain| {
            brain.rest();
            0
        });
        show_pet(hwnd, point)?;
        // Check once after pending window-manager moves. A new drag cancels this.
        RECHECK.set(Some(point));
    }
    Ok(())
}

// SAFETY: Called only on the UI thread in response to the user's menu selection.
unsafe fn edit_profile(sleeping: bool) {
    let data = MEMORY.with(|slot| {
        let slot = slot.borrow();
        let memory = slot.as_ref()?;
        Some((
            memory.pet.name.clone(),
            memory.pet.personality.clone(),
            memory.stats(sleeping),
        ))
    });
    let Some((name, personality, stats)) = data else {
        return;
    };
    // The dialog dispatches messages. No borrow of the session is held across this call.
    match unsafe { profile_dialog::show(name, personality, stats) } {
        Ok(Some((name, personality))) => save(|pet| {
            pet.name = name;
            pet.personality = personality;
        }),
        Ok(None) => {}
        Err(e) => show_error(&e),
    }
}

fn idle_ms() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };

    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            GetTickCount().wrapping_sub(info.dwTime)
        } else {
            0
        }
    }
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

// Both timer ticks and menu choices update the pose before the next paint.
// SAFETY: Called only on the owner thread with a live window.
unsafe fn update_pet(hwnd: HWND, update: impl FnOnce(&mut Behavior) -> i32) -> i32 {
    let (dx, was_sleeping, sleeping) = BRAIN.with(|brain| {
        let mut brain = brain.borrow_mut();
        let was = brain.is_sleeping();
        let dx = update(&mut brain);
        (dx, was, brain.is_sleeping())
    });

    let mut pose = WALK_CYCLE.get();
    let pose_changed = pose.advance(dx != 0);
    WALK_CYCLE.set(pose);

    unsafe {
        if sleeping != was_sleeping {
            if sleeping {
                FRAME.set(Frame::Blink);
                let _ = KillTimer(Some(hwnd), BLINK_TIMER);
            } else {
                FRAME.set(Frame::Idle);
                let _ = SetTimer(Some(hwnd), BLINK_TIMER, Frame::Idle.duration_ms(), None);
            }
        }
        if pose_changed || sleeping != was_sleeping {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
    dx
}

// SAFETY: Called from the owner's window procedure on the UI thread.
unsafe fn open_menu(hwnd: HWND) {
    if MENU_OPEN.replace(true) {
        return;
    }
    let mut before = RECT::default();
    let anchor = unsafe { GetWindowRect(hwnd, &mut before) }
        .ok()
        .map(|_| before);
    // Tracking pumps nested messages. Keep the labels stable and release the borrow first.
    let (sleeping, paused) = BRAIN.with(|brain| {
        let brain = brain.borrow();
        (brain.is_sleeping(), brain.walking_paused())
    });
    let selection = unsafe { menu::show(hwnd, sleeping, paused) };
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            MENU_OPEN.set(false);
            return;
        }
        match selection {
            Ok(Some(Command::Profile)) => {
                edit_profile(sleeping);
                if let Err(error) = bring_back(hwnd, anchor) {
                    show_error(&error);
                }
            }
            Ok(Some(Command::Feed)) => {
                if !sleeping {
                    save(Profile::feed);
                    FRAME.set(Frame::Blink);
                    let _ = SetTimer(Some(hwnd), BLINK_TIMER, Frame::Blink.duration_ms(), None);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            Ok(Some(Command::Exit)) => {
                let _ = DestroyWindow(hwnd);
            }
            Ok(Some(Command::ToggleSleep)) => {
                update_pet(hwnd, |brain| {
                    brain.toggle_sleep();
                    0
                });
                save(|pet| pet.napping = !sleeping);
            }
            Ok(Some(Command::ToggleWalking)) => {
                update_pet(hwnd, |brain| {
                    brain.toggle_walking();
                    0
                });
                save(|pet| pet.paused = !paused);
            }
            Ok(None) => {}
            Err(_) => {
                if MessageBoxW(
                    Some(hwnd),
                    w!("No se pudo abrir el menú. ¿Cerrar ChimpunkyPop?"),
                    w!("ChimpunkyPop"),
                    MB_YESNO | MB_ICONERROR | MB_DEFBUTTON2,
                ) == IDYES
                {
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
    }
    MENU_OPEN.set(false);
}

pub fn show_error(error: &Error) {
    let message = windows::core::HSTRING::from(format!("Error al ejecutar ChimpunkyPop.\n{error}"));
    // SAFETY: The message remains valid until the dialog closes.
    unsafe {
        let _ = MessageBoxW(None, &message, w!("ChimpunkyPop"), MB_OK | MB_ICONERROR);
    }
}

// SAFETY: Windows invokes this callback with a valid
// window handle and message parameters.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_RECALL_PET => LRESULT(bring_back(hwnd, None).is_ok() as isize),
            WM_TIMER if wparam.0 == SAVE_TIMER => {
                save(|_| {});
                LRESULT(0)
            }
            WM_ENDSESSION if wparam.0 != 0 => {
                // Shutdown can bypass WM_DESTROY. Avoid blocking logoff with a dialog.
                MEMORY.with(|slot| {
                    if let Some(memory) = slot.borrow().as_ref() {
                        let _ = memory.save();
                    }
                });
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == BLINK_TIMER => {
                if BRAIN.with(|b| b.borrow().is_sleeping()) {
                    return LRESULT(0);
                }
                let frame = FRAME.with(|state| {
                    let next = state.get().next();
                    state.set(next);
                    next
                });

                let _ = SetTimer(Some(hwnd), BLINK_TIMER, frame.duration_ms(), None);

                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }

            WM_TIMER if wparam.0 == WALK_TIMER => {
                if MENU_OPEN.get() {
                    return LRESULT(0);
                }
                let dragging = GetCapture() == hwnd;
                if let Some(point) = RECHECK.take()
                    && !dragging
                {
                    let mut rect = RECT::default();
                    if !IsWindowVisible(hwnd).as_bool()
                        || IsIconic(hwnd).as_bool()
                        || GetWindowRect(hwnd, &mut rect).is_err()
                        || (rect.left, rect.top) != point
                        || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0
                    {
                        let _ = show_pet(hwnd, point);
                    }
                }
                let idle = idle_ms();
                let dx = update_pet(hwnd, |brain| brain.tick_with_idle(dragging, idle));

                if dx != 0 {
                    let mut rect = RECT::default();
                    if GetWindowRect(hwnd, &mut rect).is_ok() {
                        let next_x = rect.left + dx;
                        let (x, y) = work_area(Some(&rect)).position(Some((next_x, rect.top)));
                        if x != next_x {
                            BRAIN.with(|brain| brain.borrow_mut().reverse());
                        }

                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }

                LRESULT(0)
            }

            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                let background = CreateSolidBrush(TRANSPARENT);
                let rect = RECT {
                    left: 0,
                    top: 0,
                    right: sprite::WIDTH,
                    bottom: sprite::HEIGHT,
                };

                FillRect(hdc, &rect, background);
                let _ = DeleteObject(background.into());

                for (y, row) in sprite::MONKEY.iter().enumerate() {
                    for (x, pixel) in row.chars().enumerate() {
                        if let Some((r, g, b)) = sprite::color(WALK_CYCLE.with(|cycle| {
                            let blink = FRAME.with(|state| state.get().pixel(pixel, y));
                            cycle.get().pixel(blink, x, y)
                        })) {
                            let left = x as i32 * sprite::SCALE;
                            let top = y as i32 * sprite::SCALE;

                            let rect = RECT {
                                left,
                                top,
                                right: left + sprite::SCALE,
                                bottom: top + sprite::SCALE,
                            };

                            let brush = CreateSolidBrush(rgb(r, g, b));
                            FillRect(hdc, &rect, brush);
                            let _ = DeleteObject(brush.into());
                        }
                    }
                }

                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }

            WM_LBUTTONDOWN => {
                if !MENU_OPEN.get() {
                    RECHECK.set(None);
                    let _ = SetCapture(hwnd);
                }
                LRESULT(0)
            }

            WM_MOUSEMOVE => {
                if !MENU_OPEN.get() && GetCapture() == hwnd {
                    let mut cursor = POINT::default();

                    if GetCursorPos(&mut cursor).is_ok() {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            cursor.x - sprite::WIDTH / 2,
                            cursor.y - sprite::HEIGHT / 2,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                LRESULT(0)
            }

            WM_LBUTTONUP => {
                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
                LRESULT(0)
            }

            WM_CAPTURECHANGED => LRESULT(0),

            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),

            WM_RBUTTONUP => {
                if GetCapture() != hwnd {
                    open_menu(hwnd);
                }
                LRESULT(0)
            }

            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }

            WM_DESTROY => {
                let _ = KillTimer(Some(hwnd), SAVE_TIMER);
                let _ = KillTimer(Some(hwnd), WALK_TIMER);
                let _ = KillTimer(Some(hwnd), BLINK_TIMER);
                PostQuitMessage(0);
                LRESULT(0)
            }

            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub fn run() -> Result<()> {
    let memory = match Memory::open() {
        Ok(memory) => memory,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && recall_running_pet() => {
            return Ok(());
        }
        Err(e) => return Err(memory_error(e)),
    };
    BRAIN.with(|brain| brain.replace(Behavior::restore(memory.pet.paused, memory.pet.napping)));
    FRAME.set(if memory.pet.napping {
        Frame::Blink
    } else {
        Frame::Idle
    });
    MEMORY.with(|slot| slot.replace(Some(memory)));
    let result = run_window();
    let saved = MEMORY.with(|slot| slot.take().map(|memory| memory.save()).transpose());
    result.and(saved.map(|_| ()).map_err(memory_error))
}

fn recall_running_pet() -> bool {
    // SAFETY: Look up our exact class/title and send a private, pointer-free message.
    // A timeout or a build that does not recognize it falls back to the lock warning.
    unsafe {
        let Ok(hwnd) = FindWindowW(PET_CLASS, PET_TITLE) else {
            return false;
        };
        let mut reply = 0;
        let sent = SendMessageTimeoutW(
            hwnd,
            WM_RECALL_PET,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            1000,
            Some(&mut reply),
        );
        sent.0 != 0 && reply == 1
    }
}

fn run_window() -> Result<()> {
    // SAFETY: Window creation and message dispatch occur
    // on the same thread for the lifetime of the window.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: PET_CLASS,
            lpfnWndProc: Some(window_proc),
            ..Default::default()
        };

        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }

        let x = (GetSystemMetrics(SM_CXSCREEN) - sprite::WIDTH - 100).max(0);

        let y = (GetSystemMetrics(SM_CYSCREEN) - sprite::HEIGHT - 150).max(0);

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PET_CLASS,
            PET_TITLE,
            WS_POPUP,
            x,
            y,
            sprite::WIDTH,
            sprite::HEIGHT,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        SetLayeredWindowAttributes(hwnd, TRANSPARENT, 255, LWA_COLORKEY)?;

        if FRAME.get() == Frame::Idle {
            let _ = SetTimer(Some(hwnd), BLINK_TIMER, Frame::Idle.duration_ms(), None);
        }
        if SetTimer(Some(hwnd), SAVE_TIMER, 60_000, None) == 0 {
            let err = Error::from_thread();
            let _ = DestroyWindow(hwnd);
            return Err(err);
        }

        let _ = SetTimer(Some(hwnd), WALK_TIMER, 100, None);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        #[cfg(debug_assertions)]
        println!("[OK] Ghost Window active\n[INFO] Right-click the monkey for controls");

        let mut message = MSG::default();

        loop {
            let result = GetMessageW(&mut message, None, 0, 0);

            match result.0 {
                -1 => return Err(Error::from_thread()),
                0 => break,
                _ => {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_overlay_is_shown_again_at_its_anchor() -> Result<()> {
        // SAFETY: The test thread owns a transparent, non-activating test window.
        // It has no profile, timers or dependency on a running copy of the pet.
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("ChimpunkyPop visibility test"),
                WS_POPUP,
                0,
                0,
                sprite::WIDTH,
                sprite::HEIGHT,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            let check = (|| -> Result<_> {
                SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA)?;
                let (x, y) = work_area(None).position(None);
                let anchor = RECT {
                    left: x,
                    top: y,
                    right: x + sprite::WIDTH,
                    bottom: y + sprite::HEIGHT,
                };
                bring_back(hwnd, Some(anchor))?;
                let mut rect = RECT::default();
                GetWindowRect(hwnd, &mut rect)?;
                let visible = IsWindowVisible(hwnd).as_bool();
                let topmost = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
                Ok((visible, topmost, rect.left - x, rect.top - y))
            })();
            RECHECK.set(None);
            DestroyWindow(hwnd)?;
            let (visible, topmost, dx, dy) = check?;
            assert!(visible && topmost);
            // Allow rounding when Windows converts coordinates between DPI scales.
            assert!(dx.abs() <= 1 && dy.abs() <= 1);
        }
        Ok(())
    }
}
