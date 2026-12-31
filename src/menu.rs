use windows::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::{PCWSTR, Result, w},
};

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    ToggleSleep = 1,
    ToggleWalking,
    Profile,
    Feed,
    Exit,
}

struct Popup(HMENU);

impl Drop for Popup {
    fn drop(&mut self) {
        // SAFETY: This popup is never attached to a window. We own it until tracking ends.
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}

/// The owner must be a live window on the calling thread.
pub unsafe fn show(hwnd: HWND, sleeping: bool, paused: bool) -> Result<Option<Command>> {
    let sleep = if sleeping {
        w!("Despertar")
    } else {
        w!("Dormir")
    };
    let walk = if paused {
        w!("Reanudar caminata")
    } else {
        w!("Pausar caminata")
    };

    // SAFETY: The menu, strings and cursor position outlive the synchronous tracking call.
    unsafe {
        let mut point = POINT::default();
        GetCursorPos(&mut point)?;
        let popup = Popup(CreatePopupMenu()?);
        AppendMenuW(
            popup.0,
            MF_STRING,
            Command::Profile as usize,
            w!("Mi ficha…"),
        )?;
        let feed_style = if sleeping { MF_GRAYED } else { MF_STRING };
        AppendMenuW(
            popup.0,
            feed_style,
            Command::Feed as usize,
            w!("Darle un plátano"),
        )?;
        AppendMenuW(popup.0, MF_SEPARATOR, 0, PCWSTR::null())?;
        AppendMenuW(popup.0, MF_STRING, Command::ToggleSleep as usize, sleep)?;
        AppendMenuW(popup.0, MF_STRING, Command::ToggleWalking as usize, walk)?;
        AppendMenuW(popup.0, MF_SEPARATOR, 0, PCWSTR::null())?;
        AppendMenuW(popup.0, MF_STRING, Command::Exit as usize, w!("Salir"))?;

        // TPM_RETURNCMD makes the raw BOOL carry the command ID. Zero means no selection.
        let id = TrackPopupMenu(
            popup.0,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
        .0;
        Ok([
            Command::Profile,
            Command::Feed,
            Command::ToggleSleep,
            Command::ToggleWalking,
            Command::Exit,
        ]
        .into_iter()
        .find(|command| *command as i32 == id))
    }
}
