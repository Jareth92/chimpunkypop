use std::cell::{Cell, RefCell};

use crate::{
    animation::{Frame, WalkCycle},
    behavior::Behavior,
    menu::{self, Command},
    sprite,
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
const TRANSPARENT: COLORREF = COLORREF(0x00FF00FF);

thread_local! {
    static BRAIN: RefCell<Behavior> = const { RefCell::new(Behavior::new()) };
    static WALK_CYCLE: Cell<WalkCycle> = const { Cell::new(WalkCycle::new()) };
    static FRAME: Cell<Frame> = const { Cell::new(Frame::Idle) };
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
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
    // Tracking pumps nested messages. Keep the labels stable and release the borrow first.
    let (sleeping, paused) = BRAIN.with(|brain| {
        let brain = brain.borrow();
        (brain.is_sleeping(), brain.walking_paused())
    });
    let selection = unsafe { menu::show(hwnd, sleeping, paused) };
    MENU_OPEN.set(false);

    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        match selection {
            Ok(Some(Command::Exit)) => {
                let _ = DestroyWindow(hwnd);
            }
            Ok(Some(Command::ToggleSleep)) => {
                update_pet(hwnd, |brain| {
                    brain.toggle_sleep();
                    0
                });
            }
            Ok(Some(Command::ToggleWalking)) => {
                update_pet(hwnd, |brain| {
                    brain.toggle_walking();
                    0
                });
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
}

#[cfg(not(debug_assertions))]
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
                let idle = idle_ms();
                let dx = update_pet(hwnd, |brain| brain.tick_with_idle(dragging, idle));

                if dx != 0 {
                    let mut rect = RECT::default();
                    let mut area = RECT::default();

                    if GetWindowRect(hwnd, &mut rect).is_ok()
                        && SystemParametersInfoW(
                            SPI_GETWORKAREA,
                            0,
                            Some((&mut area as *mut RECT).cast()),
                            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                        )
                        .is_ok()
                    {
                        let max_x = (area.right - sprite::WIDTH).max(area.left);

                        let max_y = (area.bottom - sprite::HEIGHT).max(area.top);

                        let mut x = rect.left + dx;

                        if x < area.left || x > max_x {
                            BRAIN.with(|brain| {
                                brain.borrow_mut().reverse();
                            });

                            x = x.clamp(area.left, max_x);
                        }

                        let y = rect.top.clamp(area.top, max_y);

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
                let _ = SetCapture(hwnd);
                LRESULT(0)
            }

            WM_MOUSEMOVE => {
                if GetCapture() == hwnd {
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
    // SAFETY: Window creation and message dispatch occur
    // on the same thread for the lifetime of the window.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class_name = w!("ChimpunkyPopGhostWindow");

        let wc = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: class_name,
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
            class_name,
            w!("ChimpunkyPop"),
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

        let _ = SetTimer(Some(hwnd), BLINK_TIMER, Frame::Idle.duration_ms(), None);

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
