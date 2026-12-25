use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{InvalidateRect, UpdateWindow},
        System::{
            LibraryLoader::GetModuleHandleW,
            Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy},
        },
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CS_DBLCLKS, CreateWindowExW, GWL_STYLE, GetClientRect, GetWindowPlacement, GetWindowRect, HTBOTTOM,
                HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST,
                HWND_TOPMOST, IDC_CROSS, IsIconic, IsZoomed, LoadCursorW, MINMAXINFO, SC_SIZE, SET_WINDOW_POS_FLAGS,
                SHOW_WINDOW_CMD, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPlacement,
                SetWindowPos, ShowWindow, WINDOW_STYLE, WINDOWPLACEMENT, WM_APP, WM_DPICHANGED, WM_GETDPISCALEDSIZE,
                WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_SETCURSOR, WM_SYSCOMMAND, WMSZ_LEFT, WNDCLASSEXW,
                WS_CAPTION, WS_CLIPCHILDREN, WS_EX_TOPMOST, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU, WVR_REDRAW,
            },
        },
    },
    core::{HSTRING, PCWSTR, Result, w},
};

use super::{
    chrome_painter::window_edge,
    messages::{client_origin, low_word, point_from, show_cursor},
    window_state::{self, Message},
};
use crate::{
    application::{caption::WindowState, pin::Standing, window_edges::edge_at},
    domain::{
        geometry::{Rect, Scale, Size},
        input::Cursor,
        selection::{Handle, Side},
    },
    infrastructure::{
        app_icon::executable_icon,
        gdi::{from_win_rect, win_rect},
        screen_areas::{class_of, thread_windows, work_area_around, work_area_of, work_area_shift},
        theme::system_theme,
        window_frame::{color_border, round_corners, wait_for_the_next_frame},
    },
};

pub const CLASS_NAME: PCWSTR = w!("capta.editor");
pub const WARN_BEFORE_QUITTING: u32 = WM_APP + 10;
pub const HAS_UNSAVED_DRAWINGS: LRESULT = LRESULT(1);
pub const HAS_NOTHING_TO_LOSE: LRESULT = LRESULT(0);

pub const CLASS: &str = "capta.editor";
const ALLOWS_ENDING: LRESULT = LRESULT(1);
const HOLDS_ENDING: LRESULT = LRESULT(0);
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
const ORDER_ONLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);
const MOVE_AND_RESIZE: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0 | SWP_NOACTIVATE.0);

pub fn register_class() -> Result<()> {
    window_state::register_class(WNDCLASSEXW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(empty_proc),
        hCursor: unsafe { LoadCursorW(None, IDC_CROSS)? },
        hIcon: executable_icon().unwrap_or_default(),
        lpszClassName: CLASS_NAME,
        ..Default::default()
    })
}

pub fn create(area: Rect, title: &str) -> Result<HWND> {
    let window = unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            WS_EX_TOPMOST,
            CLASS_NAME,
            &HSTRING::from(title),
            STYLE,
            area.left,
            area.top,
            area.width(),
            area.height(),
            None,
            None,
            Some(instance.into()),
            None,
        )
    }?;

    round_corners(window);
    color_border(window, window_edge(system_theme()));

    Ok(window)
}

pub fn warn_before_quitting() -> bool {
    let editors = thread_windows().into_iter().filter(|window| class_of(*window) == CLASS);
    let answers = editors.map(|window| unsafe { SendMessageW(window, WARN_BEFORE_QUITTING, None, None) });

    answers.filter(|answer| *answer == HAS_UNSAVED_DRAWINGS).count() > 0
}

pub fn hold_ending_for(window: HWND, warned: LRESULT, reason: &str) -> LRESULT {
    if warned != HAS_UNSAVED_DRAWINGS {
        return ALLOWS_ENDING;
    }

    let _ = unsafe { ShutdownBlockReasonCreate(window, &HSTRING::from(reason)) };

    HOLDS_ENDING
}

pub fn ending_settled(window: HWND, is_ending: WPARAM) -> LRESULT {
    if is_ending.0 == 0 {
        let _ = unsafe { ShutdownBlockReasonDestroy(window) };
    }

    LRESULT(0)
}

pub fn show_at(window: HWND, area: Rect) {
    wait_for_the_next_frame();
    place(window, area);
    show(window);
}

pub fn show(window: HWND) {
    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = InvalidateRect(Some(window), None, false);
        let _ = UpdateWindow(window);
        let _ = SetForegroundWindow(window);
    }
}

pub fn cut_out_the_children(window: HWND) {
    unsafe { SetWindowLongPtrW(window, GWL_STYLE, (STYLE.0 | WS_CLIPCHILDREN.0) as isize) };
}

pub fn lead_the_other_windows(window: HWND) {
    let _ = unsafe { SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, ORDER_ONLY) };
}

pub fn stay_on_top(window: HWND) {
    let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, ORDER_ONLY) };
}

pub fn bring_forward(window: HWND) {
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }

        let _ = SetForegroundWindow(window);
    }
}

pub fn scale_of(window: HWND) -> Scale {
    Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32)
}

pub fn size_when_placed(window: HWND, area: Rect) -> Size {
    match state_of(window) {
        WindowState::Maximized => size_of_client(window),
        WindowState::Restored => area.size(),
    }
}

pub fn size_of_client(window: HWND) -> Size {
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut client) };

    from_win_rect(client).size()
}

pub fn state_of(window: HWND) -> WindowState {
    match is_maximized(window) {
        true => WindowState::Maximized,
        false => WindowState::Restored,
    }
}

pub fn area_of(window: HWND) -> Rect {
    let mut area = RECT::default();
    let _ = unsafe { GetWindowRect(window, &mut area) };

    from_win_rect(area)
}

pub fn standing_of(window: HWND) -> Standing {
    let area = restored_area(window);

    Standing { window: area, work: work_area_of(window).unwrap_or(area) }
}

pub fn place(window: HWND, area: Rect) {
    if is_maximized(window) {
        place_as(window, area, SW_SHOWMAXIMIZED);
        return;
    }

    let _ = unsafe { SetWindowPos(window, None, area.left, area.top, area.width(), area.height(), MOVE_AND_RESIZE) };
}

pub fn restore_to(window: HWND, area: Rect) {
    if is_maximized(window) {
        place_as(window, area, SW_SHOWNORMAL);
    }

    place(window, area);
}

pub fn handle_frame(message: Message) -> Option<LRESULT> {
    match message.id {
        WM_NCCALCSIZE => Some(paint_over_the_whole_frame(message)),
        WM_NCHITTEST => edge_under(message).map(|edge| LRESULT(hit_code(edge) as isize)),
        WM_GETDPISCALEDSIZE => keep_the_size(message),
        WM_DPICHANGED => Some(LRESULT(0)),
        WM_SETCURSOR => cursor_over(low_word(message.lparam.0 as usize)).map(show_edge_cursor),
        WM_NCLBUTTONDOWN => sizing_from(message.wparam.0 as u32).map(|sizing| start_sizing(message, sizing)),
        _ => None,
    }
}

pub fn follow_the_pull(wparam: WPARAM, lparam: LPARAM, pull: impl FnOnce(Handle, Rect) -> Rect) -> Option<LRESULT> {
    let edge = pulled_edge(wparam.0 as u32)?;
    let proposed = unsafe { (lparam.0 as *mut RECT).as_mut() }?;
    *proposed = win_rect(pull(edge, from_win_rect(*proposed)));

    Some(LRESULT(1))
}

pub fn limit_size(lparam: LPARAM, smallest: Size) -> LRESULT {
    if let Some(limits) = unsafe { (lparam.0 as *mut MINMAXINFO).as_mut() } {
        limits.ptMinTrackSize = POINT { x: smallest.width, y: smallest.height };
    }

    LRESULT(0)
}

unsafe extern "system" fn empty_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    handle_frame(message).unwrap_or_else(|| window_state::default_handling(message))
}

fn keep_the_size(message: Message) -> Option<LRESULT> {
    let size = unsafe { (message.lparam.0 as *mut SIZE).as_mut() }?;
    let area = area_of(message.window);
    *size = SIZE { cx: area.width(), cy: area.height() };

    Some(LRESULT(1))
}

fn paint_over_the_whole_frame(message: Message) -> LRESULT {
    let Message { window, wparam, lparam, .. } = message;

    if let Some(area) = unsafe { (lparam.0 as *mut RECT).as_mut() }.filter(|_| is_maximized(window)) {
        *area = work_area_around(from_win_rect(*area)).map_or(*area, win_rect);
    }

    LRESULT([0, WVR_REDRAW as isize][usize::from(wparam.0 != 0)])
}

fn edge_under(message: Message) -> Option<Handle> {
    let Message { window, lparam, .. } = message;
    let at = point_from(lparam).translated(client_origin(window).opposite());

    edge_at(size_of_client(window), at, scale_of(window)).filter(|_| !is_maximized(window))
}

fn cursor_over(hit: u32) -> Option<Cursor> {
    match hit {
        HTLEFT | HTRIGHT => Some(Cursor::ResizeHorizontal),
        HTTOP | HTBOTTOM => Some(Cursor::ResizeVertical),
        HTTOPLEFT | HTBOTTOMRIGHT => Some(Cursor::ResizeDiagonal),
        HTTOPRIGHT | HTBOTTOMLEFT => Some(Cursor::ResizeAntiDiagonal),
        _ => None,
    }
}

fn show_edge_cursor(cursor: Cursor) -> LRESULT {
    show_cursor(cursor);

    LRESULT(1)
}

fn sizing_from(hit: u32) -> Option<u32> {
    (HTLEFT..=HTBOTTOMRIGHT).contains(&hit).then(|| SC_SIZE + WMSZ_LEFT + hit - HTLEFT)
}

fn pulled_edge(sizing: u32) -> Option<Handle> {
    let sides = [None, Some(Side::Start), Some(Side::End)];
    let mut edges = sides.into_iter().flat_map(|horizontal| sides.map(|vertical| Handle { horizontal, vertical }));

    edges.find(|edge| sizing_from(hit_code(*edge)) == Some(SC_SIZE + sizing))
}

fn start_sizing(message: Message, sizing: u32) -> LRESULT {
    window_state::default_handling(Message {
        id: WM_SYSCOMMAND,
        wparam: WPARAM(sizing as usize),
        ..message
    })
}

fn hit_code(edge: Handle) -> u32 {
    match (edge.horizontal, edge.vertical) {
        (Some(Side::Start), Some(Side::Start)) => HTTOPLEFT,
        (Some(Side::End), Some(Side::Start)) => HTTOPRIGHT,
        (Some(Side::Start), Some(Side::End)) => HTBOTTOMLEFT,
        (Some(Side::End), Some(Side::End)) => HTBOTTOMRIGHT,
        (Some(Side::Start), None) => HTLEFT,
        (Some(Side::End), None) => HTRIGHT,
        (None, Some(Side::Start)) => HTTOP,
        (None, Some(Side::End)) => HTBOTTOM,
        (None, None) => HTCLIENT,
    }
}

fn is_maximized(window: HWND) -> bool {
    unsafe { IsZoomed(window) }.as_bool()
}

fn restored_area(window: HWND) -> Rect {
    let placement = placement_of(window).filter(|_| is_maximized(window));

    placement.map_or_else(
        || area_of(window),
        |placement| from_win_rect(placement.rcNormalPosition).translated(work_area_shift(window)),
    )
}

fn place_as(window: HWND, area: Rect, state: SHOW_WINDOW_CMD) {
    let Some(placement) = placement_of(window) else {
        return;
    };

    let placed = WINDOWPLACEMENT {
        showCmd: state.0 as u32,
        rcNormalPosition: win_rect(area.translated(work_area_shift(window).opposite())),
        ..placement
    };

    let _ = unsafe { SetWindowPlacement(window, &placed) };
}

fn placement_of(window: HWND) -> Option<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };

    unsafe { GetWindowPlacement(window, &mut placement) }.ok()?;

    Some(placement)
}

#[cfg(test)]
pub mod tests {
    use windows::{
        Win32::{
            System::Shutdown::ShutdownBlockReasonQuery,
            UI::WindowsAndMessaging::{
                DestroyWindow, HTCAPTION, WMSZ_BOTTOM, WMSZ_BOTTOMRIGHT, WMSZ_TOP, WMSZ_TOPLEFT,
            },
        },
        core::PWSTR,
    };

    use super::*;

    const EDITOR_AREA: Rect = Rect { left: 0, top: 0, right: 200, bottom: 100 };

    unsafe extern "system" fn unsaved_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match id {
            WARN_BEFORE_QUITTING => HAS_UNSAVED_DRAWINGS,
            _ => window_state::default_handling(Message { window, id, wparam, lparam }),
        }
    }

    pub fn unsaved_editor() -> HWND {
        let _ = register_class();
        let unsaved = create(EDITOR_AREA, "unsaved").unwrap();
        window_state::become_window_of(unsaved, (), unsaved_proc);

        unsaved
    }

    #[test]
    fn quitting_is_held_back_only_while_an_editor_has_unsaved_drawings() {
        let _ = register_class();
        let plain = create(EDITOR_AREA, "plain").unwrap();
        let is_held_back_by_plain_editors = warn_before_quitting();
        let unsaved = unsaved_editor();
        let is_held_back = warn_before_quitting();

        for window in [plain, unsaved] {
            unsafe { DestroyWindow(window) }.unwrap();
        }

        assert!(!is_held_back_by_plain_editors && is_held_back);
        assert!(!warn_before_quitting());
    }

    #[test]
    fn a_monitor_of_another_scale_does_not_shrink_the_window_around_its_picture() {
        let _ = register_class();
        let window = create(EDITOR_AREA, "moving").unwrap();
        let mut size = SIZE {
            cx: EDITOR_AREA.width() * 2 / 3,
            cy: EDITOR_AREA.height() * 2 / 3,
        };
        let tell = |id: u32, lparam: LPARAM| handle_frame(Message { window, id, wparam: WPARAM(96), lparam });
        let asked = tell(WM_GETDPISCALEDSIZE, LPARAM(&raw mut size as isize));
        let moved = tell(WM_DPICHANGED, LPARAM(0));
        unsafe { DestroyWindow(window) }.unwrap();

        assert_eq!((asked, moved), (Some(LRESULT(1)), Some(LRESULT(0))));
        assert_eq!((size.cx, size.cy), (EDITOR_AREA.width(), EDITOR_AREA.height()));
    }

    #[test]
    fn windows_is_held_from_shutting_down_only_by_unsaved_drawings_and_let_go_once_it_gives_up() {
        let _ = register_class();
        let window = create(EDITOR_AREA, "ending").unwrap();
        let reason = || {
            let mut room = [0u16; 64];
            let mut length = room.len() as u32;
            let is_held = unsafe { ShutdownBlockReasonQuery(window, Some(PWSTR(room.as_mut_ptr())), &mut length) };

            is_held
                .is_ok()
                .then(|| String::from_utf16_lossy(&room[..length as usize]).trim_end_matches('\0').to_string())
        };
        let free = hold_ending_for(window, HAS_NOTHING_TO_LOSE, "unsaved");
        let held = hold_ending_for(window, HAS_UNSAVED_DRAWINGS, "unsaved");
        let told = reason();
        ending_settled(window, WPARAM(0));
        let after = reason();
        unsafe { DestroyWindow(window) }.unwrap();

        assert_eq!((free, held), (ALLOWS_ENDING, HOLDS_ENDING));
        assert_eq!((told.as_deref(), after), (Some("unsaved"), None));
    }

    #[test]
    fn a_press_on_an_edge_asks_windows_to_pull_that_edge_and_the_title_does_not() {
        assert_eq!(sizing_from(HTLEFT), Some(SC_SIZE + WMSZ_LEFT));
        assert_eq!(sizing_from(HTTOP), Some(SC_SIZE + WMSZ_TOP));
        assert_eq!(sizing_from(HTBOTTOMRIGHT), Some(SC_SIZE + WMSZ_BOTTOMRIGHT));
        assert_eq!(sizing_from(HTCAPTION), None);
        assert_eq!(sizing_from(HTCLIENT), None);
    }

    #[test]
    fn the_edge_windows_pulls_is_read_back_from_its_sizing_code() {
        let top_left = Handle { horizontal: Some(Side::Start), vertical: Some(Side::Start) };
        let bottom = Handle { horizontal: None, vertical: Some(Side::End) };

        assert_eq!(pulled_edge(WMSZ_LEFT), Some(Handle { horizontal: Some(Side::Start), vertical: None }));
        assert_eq!([WMSZ_TOPLEFT, WMSZ_BOTTOM].map(pulled_edge), [Some(top_left), Some(bottom)]);
        assert_eq!(pulled_edge(0), None);
    }

    #[test]
    fn each_edge_shows_the_arrows_of_the_way_it_moves() {
        let edge = |horizontal, vertical| Handle { horizontal, vertical };
        let sides = [None, Some(Side::Start), Some(Side::End)];

        for edge in sides.into_iter().flat_map(|across| sides.map(|down| edge(across, down))) {
            let expected = (edge != Handle::BODY).then(|| edge.cursor());

            assert_eq!(cursor_over(hit_code(edge)), expected);
        }
    }
}
