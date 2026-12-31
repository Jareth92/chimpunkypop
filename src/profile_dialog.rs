//! Native profile editor, opened only by an explicit menu selection.
use std::cell::Cell;

use crate::memory::{MAX_CHARS, valid_label};
use windows::{
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
    core::{Error, HSTRING, Result, w},
};

const STATS: i32 = 100;
const NAME: i32 = 101;
const TRAIT: i32 = 102;
const NAME_LABEL: i32 = 103;
const TRAIT_LABEL: i32 = 104;

// Standard DLGTEMPLATE and DLGITEMTEMPLATE use 16-bit strings and 4-byte item boundaries.
// All titles start empty. WM_INITDIALOG supplies the localized and variable-length text.
#[repr(C, align(4))]
struct Item {
    header: DLGITEMTEMPLATE,
    class: [u16; 2],
    title: u16,
    data_size: u16,
}

impl Item {
    fn new(id: i32, class: u16, style: u32, [x, y, cx, cy]: [i16; 4]) -> Self {
        Self {
            header: DLGITEMTEMPLATE {
                id: id as u16,
                style: (WS_CHILD | WS_VISIBLE).0 | style,
                x,
                y,
                cx,
                cy,
                ..Default::default()
            },
            class: [0xffff, class],
            title: 0,
            data_size: 0,
        }
    }
}

#[repr(C, align(4))]
struct Template {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
    points: u16,
    font: [u16; 9],
    items: [Item; 7],
}

const _: () = {
    assert!(std::mem::offset_of!(Template, items) == 44);
    assert!(std::mem::size_of::<Item>() == 28);
};

fn template() -> Template {
    const BUTTON: u16 = 0x80;
    const EDIT: u16 = 0x81;
    const LABEL: u16 = 0x82;
    let edit = (WS_TABSTOP | WS_BORDER).0 | ES_AUTOHSCROLL as u32;
    let items = [
        Item::new(STATS, LABEL, 0, [12, 10, 222, 62]),
        Item::new(NAME_LABEL, LABEL, 0, [12, 80, 61, 13]),
        Item::new(NAME, EDIT, edit, [76, 77, 158, 15]),
        Item::new(TRAIT_LABEL, LABEL, 0, [12, 102, 61, 13]),
        Item::new(TRAIT, EDIT, edit, [76, 99, 158, 15]),
        Item::new(
            IDOK.0,
            BUTTON,
            WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
            [111, 128, 58, 17],
        ),
        Item::new(IDCANCEL.0, BUTTON, WS_TABSTOP.0, [176, 128, 58, 17]),
    ];
    Template {
        header: DLGTEMPLATE {
            style: (WS_POPUP | WS_CAPTION | WS_SYSMENU).0
                | (DS_CENTER | DS_MODALFRAME | DS_SETFONT) as u32,
            dwExtendedStyle: WS_EX_TOPMOST.0,
            cdit: items.len() as u16,
            cx: 246,
            cy: 156,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
        points: 10,
        font: (*b"Segoe UI\0").map(u16::from),
        items,
    }
}

// The modal call runs on the UI thread. Move data in and out without storing pointers
// in window properties or holding a RefCell borrow while Windows dispatches messages.
thread_local! {
    static INPUT: Cell<Option<(String, String, String)>> = const { Cell::new(None) };
    static OUTPUT: Cell<Option<(String, String)>> = const { Cell::new(None) };
}

// SAFETY: Only called with an edit control belonging to this live dialog.
unsafe fn read_label(hwnd: HWND, id: i32) -> Option<String> {
    // Leave room for two UTF-16 units per character plus overflow detection and NUL.
    let mut text = [0; MAX_CHARS * 2 + 2];
    let len = unsafe { GetDlgItemTextW(hwnd, id, &mut text) } as usize;
    if len == text.len() - 1 {
        return None;
    }
    let value = String::from_utf16(&text[..len]).ok()?.trim().to_owned();
    valid_label(&value).then_some(value)
}

// SAFETY: DialogBoxIndirectParamW invokes this procedure while its controls exist.
unsafe extern "system" fn dialog_proc(hwnd: HWND, msg: u32, wp: WPARAM, _: LPARAM) -> isize {
    unsafe {
        match msg {
            WM_INITDIALOG => {
                let Some((name, personality, stats)) = INPUT.take() else {
                    return 0;
                };
                let _ = SetWindowTextW(hwnd, w!("ChimpunkyPop · Mi ficha"));
                let _ = SetDlgItemTextW(hwnd, STATS, &HSTRING::from(stats));
                let _ = SetDlgItemTextW(hwnd, NAME_LABEL, w!("&Nombre"));
                let _ = SetDlgItemTextW(hwnd, NAME, &HSTRING::from(name));
                let _ = SetDlgItemTextW(hwnd, TRAIT_LABEL, w!("&Personalidad"));
                let _ = SetDlgItemTextW(hwnd, TRAIT, &HSTRING::from(personality));
                let _ = SetDlgItemTextW(hwnd, IDOK.0, w!("Guardar"));
                let _ = SetDlgItemTextW(hwnd, IDCANCEL.0, w!("Cancelar"));
            }
            WM_COMMAND if (wp.0 & 0xffff) as i32 == IDOK.0 => {
                match (read_label(hwnd, NAME), read_label(hwnd, TRAIT)) {
                    (Some(name), Some(personality)) => {
                        OUTPUT.set(Some((name, personality)));
                        let _ = EndDialog(hwnd, IDOK.0 as isize);
                    }
                    _ => {
                        let _ = MessageBoxW(
                            Some(hwnd),
                            w!("Usa de 1 a 24 caracteres en cada campo."),
                            w!("ChimpunkyPop"),
                            MB_ICONWARNING | MB_OK,
                        );
                    }
                }
            }
            WM_COMMAND if (wp.0 & 0xffff) as i32 == IDCANCEL.0 => {
                let _ = EndDialog(hwnd, IDCANCEL.0 as isize);
            }
            WM_CLOSE => {
                let _ = EndDialog(hwnd, IDCANCEL.0 as isize);
            }
            _ => return 0,
        }
        1
    }
}

// SAFETY: The caller opens at most one editor on its thread.
pub unsafe fn show(
    name: String,
    personality: String,
    stats: String,
) -> Result<Option<(String, String)>> {
    let instance = unsafe { GetModuleHandleW(None)? };
    let layout = template();
    INPUT.set(Some((name, personality, stats)));
    OUTPUT.set(None);
    // Keep the non-activating overlay out of the dialog's owner activation cycle.
    // The UI thread guards input while this synchronous call owns the template.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(instance.into()),
            (&raw const layout).cast(),
            None,
            Some(dialog_proc),
            LPARAM(0),
        )
    };
    INPUT.set(None);
    match result {
        -1 | 0 => Err(Error::from_thread()),
        r if r == IDOK.0 as isize => Ok(OUTPUT.take()),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_creates_and_populates_hidden_profile_controls() -> Result<()> {
        let layout = template();
        INPUT.set(Some((
            "Chañito 🐒".into(),
            "Travieso".into(),
            "12 XP".into(),
        )));
        // SAFETY: Use the real template without WS_VISIBLE or a modal loop.
        // The test owns the dialog and destroys it on the creating thread.
        unsafe {
            let dialog = CreateDialogIndirectParamW(
                Some(GetModuleHandleW(None)?.into()),
                (&raw const layout).cast(),
                None,
                Some(dialog_proc),
                LPARAM(0),
            )?;
            let visible = IsWindowVisible(dialog).as_bool();
            let name = read_label(dialog, NAME);
            let personality = read_label(dialog, TRAIT);
            let stats = read_label(dialog, STATS);
            let buttons = GetDlgItem(Some(dialog), IDOK.0).is_ok()
                && GetDlgItem(Some(dialog), IDCANCEL.0).is_ok();
            DestroyWindow(dialog)?;
            assert!(!visible && buttons);
            assert_eq!(name.as_deref(), Some("Chañito 🐒"));
            assert_eq!(personality.as_deref(), Some("Travieso"));
            assert_eq!(stats.as_deref(), Some("12 XP"));
        }
        Ok(())
    }
}
