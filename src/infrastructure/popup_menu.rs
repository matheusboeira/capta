use std::iter;

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::{DeleteObject, HBITMAP},
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetMenuItemCount, HMENU, InsertMenuItemW,
                MENU_ITEM_STATE, MENUINFO, MENUITEMINFOW, MF_SEPARATOR, MFS_DISABLED, MFS_ENABLED, MIIM_BITMAP,
                MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MIM_STYLE, MNS_CHECKORBMP, PostMessageW,
                SetForegroundWindow, SetMenuInfo, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
            },
        },
    },
    core::{PWSTR, Result},
};

use super::{
    app_icon::small_icon_side,
    chrome_canvas::{ChromeCanvas, Tint},
    frame::Frame,
    icons::Icon,
    theme::system_theme,
};
use crate::domain::{
    geometry::{Point, Size},
    shapes::Color,
};

const FIRST_COMMAND: i32 = 1;
const NO_COMMAND: u32 = 0;
const ICON_COLORS: [Color; 2] =
    [Color { red: 0xFF, green: 0xFF, blue: 0xFF }, Color { red: 0x1A, green: 0x1A, blue: 0x1A }];

pub enum Entry {
    Command { id: i32, label: String, icon: Option<Icon> },
    Note(String),
    Submenu { label: String, icon: Icon, entries: Vec<Entry> },
}

struct Item<'a> {
    label: &'a str,
    icon: Option<Icon>,
    id: u32,
    state: MENU_ITEM_STATE,
    submenu: Option<HMENU>,
}

impl Entry {
    pub fn command(id: i32, label: &str, icon: Icon) -> Entry {
        Entry::Command { id, label: label.into(), icon: Some(icon) }
    }
}

impl Item<'_> {
    fn enabled(label: &str, icon: Option<Icon>, id: u32) -> Item<'_> {
        Item { label, icon, id, state: MFS_ENABLED, submenu: None }
    }

    fn opening(label: &str, icon: Icon, submenu: HMENU) -> Item<'_> {
        Item {
            label,
            icon: Some(icon),
            id: NO_COMMAND,
            state: MFS_ENABLED,
            submenu: Some(submenu),
        }
    }

    fn disabled(label: &str) -> Item<'_> {
        Item {
            label,
            icon: None,
            id: NO_COMMAND,
            state: MFS_DISABLED,
            submenu: None,
        }
    }
}

struct Menu {
    handle: HMENU,
    icon_side: i32,
    ink: Color,
    bitmaps: Vec<HBITMAP>,
}

pub fn show(window: HWND, groups: &[&[Entry]]) -> Result<i32> {
    let ink = ICON_COLORS[system_theme() as usize];
    let mut menu = Menu::new(small_icon_side(unsafe { GetDpiForWindow(window) }), ink)?;
    menu.fill(groups)?;

    Ok(track(window, menu.handle))
}

pub fn command_at(index: usize) -> i32 {
    FIRST_COMMAND + index as i32
}

pub fn index_of(command: i32) -> Option<usize> {
    usize::try_from(command - FIRST_COMMAND).ok()
}

impl Menu {
    fn new(icon_side: i32, ink: Color) -> Result<Menu> {
        Ok(Menu { handle: popup()?, icon_side, ink, bitmaps: Vec::new() })
    }

    fn fill(&mut self, groups: &[&[Entry]]) -> Result<()> {
        let handle = self.handle;
        let filled = groups.iter().filter(|group| !group.is_empty());

        for (index, group) in filled.enumerate() {
            if index > 0 {
                unsafe { AppendMenuW(handle, MF_SEPARATOR, 0, None)? };
            }

            self.append_all(handle, group)?;
        }

        Ok(())
    }

    fn append_all(&mut self, menu: HMENU, entries: &[Entry]) -> Result<()> {
        entries.iter().try_for_each(|entry| self.append(menu, entry))
    }

    fn append(&mut self, menu: HMENU, entry: &Entry) -> Result<()> {
        match entry {
            Entry::Command { id, label, icon } => self.insert(menu, Item::enabled(label, *icon, *id as u32)),
            Entry::Note(label) => self.insert(menu, Item::disabled(label)),
            Entry::Submenu { label, icon, entries } => self.append_submenu(menu, label, *icon, entries),
        }
    }

    fn append_submenu(&mut self, menu: HMENU, label: &str, icon: Icon, entries: &[Entry]) -> Result<()> {
        let submenu = popup()?;
        let item = Item::opening(label, icon, submenu);
        let appended = self.append_all(submenu, entries).and_then(|_| self.insert(menu, item));

        appended.inspect_err(|_| {
            let _ = unsafe { DestroyMenu(submenu) };
        })
    }

    fn insert(&mut self, menu: HMENU, item: Item) -> Result<()> {
        let bitmap = item.icon.map(|icon| drawn_icon(icon, self.icon_side, self.ink)).transpose()?;
        self.bitmaps.extend(bitmap);
        let mut text: Vec<u16> = item.label.encode_utf16().chain(iter::once(0)).collect();

        let info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID | MIIM_STRING | MIIM_STATE | MIIM_BITMAP | MIIM_SUBMENU,
            fState: item.state,
            wID: item.id,
            hSubMenu: item.submenu.unwrap_or_default(),
            hbmpItem: bitmap.unwrap_or_default(),
            dwTypeData: PWSTR(text.as_mut_ptr()),
            ..Default::default()
        };

        let end = unsafe { GetMenuItemCount(Some(menu)) } as u32;

        unsafe { InsertMenuItemW(menu, end, true, &info) }
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.handle) };

        for bitmap in &self.bitmaps {
            let _ = unsafe { DeleteObject((*bitmap).into()) };
        }
    }
}

fn popup() -> Result<HMENU> {
    let menu = unsafe { CreatePopupMenu()? };
    let info = MENUINFO {
        cbSize: size_of::<MENUINFO>() as u32,
        fMask: MIM_STYLE,
        dwStyle: MNS_CHECKORBMP,
        ..Default::default()
    };

    let styled = unsafe { SetMenuInfo(menu, &info) };

    styled.map(|_| menu).inspect_err(|_| {
        let _ = unsafe { DestroyMenu(menu) };
    })
}

fn drawn_icon(icon: Icon, side: i32, ink: Color) -> Result<HBITMAP> {
    icon_frame(icon, side, ink).map(Frame::into_bitmap)
}

fn icon_frame(icon: Icon, side: i32, ink: Color) -> Result<Frame> {
    let mut frame = Frame::blank(Size { width: side, height: side })?;
    let area = frame.bounds();
    ChromeCanvas::new(&mut frame, Point::default()).icon(icon, area, Tint::opaque(ink));

    Ok(frame)
}

fn track(window: HWND, menu: HMENU) -> i32 {
    let mut cursor = POINT::default();

    unsafe {
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(window);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, cursor.x, cursor.y, None, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));

        picked.0
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};

    use super::*;
    use crate::infrastructure::icons;

    const MENU_ICONS: [Icon; 9] = [
        icons::VIEWFINDER,
        icons::TIMER,
        icons::RECENT,
        icons::GEAR,
        icons::POWER,
        icons::COPY,
        icons::COPY_TEXT,
        icons::SAVE,
        icons::CLOSE,
    ];

    const ICON_SIDES: [i32; 3] = [16, 20, 24];
    const CENTERING_TOLERANCE: i32 = 1;

    fn inked_columns_and_rows(frame: &Frame, side: i32) -> ([i32; 2], [i32; 2]) {
        let inked = |x: i32, y: i32| frame.pixels()[(y * side + x) as usize] >> 24 > 0;
        let columns: Vec<i32> = (0..side).filter(|x| (0..side).any(|y| inked(*x, y))).collect();
        let rows: Vec<i32> = (0..side).filter(|y| (0..side).any(|x| inked(x, *y))).collect();

        ([columns[0], columns[columns.len() - 1]], [rows[0], rows[rows.len() - 1]])
    }

    #[test]
    fn every_menu_icon_sits_in_the_middle_of_its_square() {
        for side in ICON_SIDES {
            for icon in MENU_ICONS {
                let frame = icon_frame(icon, side, ICON_COLORS[0]).unwrap();
                let ([left, right], [top, bottom]) = inked_columns_and_rows(&frame, side);

                assert!((left - (side - 1 - right)).abs() <= CENTERING_TOLERANCE, "{side}: {left}..{right}");
                assert!((top - (side - 1 - bottom)).abs() <= CENTERING_TOLERANCE, "{side}: {top}..{bottom}");
            }
        }
    }

    #[test]
    fn a_menu_icon_is_a_bitmap_of_the_small_icon_size() {
        let bitmap = drawn_icon(icons::GEAR, 20, ICON_COLORS[0]).unwrap();
        let mut details = BITMAP::default();
        let read = unsafe { GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut details).cast())) };
        let _ = unsafe { DeleteObject(bitmap.into()) };

        assert!(read > 0);
        assert_eq!((details.bmWidth, details.bmHeight, details.bmBitsPixel), (20, 20, 32));
    }

    #[test]
    fn commands_count_from_one_and_map_back_to_their_place() {
        assert_eq!(command_at(0), 1);
        assert_eq!(index_of(command_at(3)), Some(3));
        assert_eq!(index_of(0), None);
    }
}
