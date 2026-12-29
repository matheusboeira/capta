use tiny_skia::{Path, PathBuilder, Rect};

use super::renderer::push_rounded;
use crate::domain::geometry::Vector;

const OPEN_SHACKLE_END: f32 = 341.0;

pub const GRID: f32 = 24.0;
pub const STROKE_WIDTH: f32 = 2.0;

#[derive(Clone, Copy)]
pub struct Icon(fn(&mut PathBuilder));

pub const PEN: Icon = Icon(pen);
pub const POINTER: Icon = Icon(pointer);
pub const LINE: Icon = Icon(line);
pub const ARROW: Icon = Icon(arrow);
pub const TWO_HEADS: Icon = Icon(two_heads);
pub const FILLED: Icon = Icon(filled);
pub const ROUNDED: Icon = Icon(rounded);
pub const SQUARE_ENDS: Icon = Icon(square_ends);
pub const RECTANGLE: Icon = Icon(rectangle);
pub const ELLIPSE: Icon = Icon(ellipse);
pub const MARKER: Icon = Icon(marker);
pub const PIXELATE: Icon = Icon(pixelate);
pub const SPOTLIGHT: Icon = Icon(spotlight);
pub const BLUR: Icon = Icon(blur);
pub const MAGNIFIER: Icon = Icon(magnifier);
pub const ROUND: Icon = Icon(round);
pub const TEXT: Icon = Icon(text);
pub const TEXT_ON_PLATE: Icon = Icon(text_on_plate);
pub const HOLLOW_TEXT: Icon = Icon(hollow_text);
pub const BADGE: Icon = Icon(badge);
pub const BACKDROP: Icon = Icon(backdrop);
pub const JOIN: Icon = Icon(join);
pub const SIDE_BY_SIDE: Icon = Icon(side_by_side);
pub const STACKED: Icon = Icon(stacked);
pub const IN_A_GRID: Icon = Icon(in_a_grid);
pub const PASTE: Icon = Icon(paste);
pub const STRIP: Icon = Icon(strip);
pub const SCISSORS: Icon = Icon(scissors);
pub const DUPLICATE: Icon = Icon(duplicate);
pub const SHADOWED: Icon = Icon(shadowed);
pub const PIECES: [Icon; 2] = [Icon(upper_piece), Icon(lower_piece)];
pub const CORNER: Icon = Icon(corner);
pub const TEAR: Icon = Icon(tear);
pub const DASHED: Icon = Icon(dashed);
pub const UNDO: Icon = Icon(undo);
pub const REDO: Icon = Icon(redo);
pub const PIPETTE: Icon = Icon(pipette);
pub const COPY: Icon = Icon(copy);
pub const COPY_TEXT: Icon = Icon(copy_text);
pub const LINK: Icon = Icon(link);
pub const PAYMENT: Icon = Icon(payment);
pub const WARNING: Icon = Icon(warning);
pub const TRASH: Icon = Icon(trash);
pub const MINUS: Icon = Icon(minus);
pub const PLUS: Icon = Icon(plus);
pub const SAVE: Icon = Icon(save);
pub const PIN: Icon = Icon(pin);
pub const SCROLL: Icon = Icon(scroll);
pub const RECORD: Icon = Icon(record);
pub const LOCK: Icon = Icon(lock);
pub const UNLOCK: Icon = Icon(unlock);
pub const STOP: Icon = Icon(stop);
pub const PAUSE: Icon = Icon(pause);
pub const RESUME: Icon = Icon(resume);
pub const PREVIOUS_FRAME: Icon = Icon(previous_frame);
pub const NEXT_FRAME: Icon = Icon(next_frame);
pub const MAXIMIZE: Icon = Icon(maximize);
pub const RESTORE: Icon = Icon(restore);
pub const CLOSE: Icon = Icon(close);
pub const SEARCH: Icon = Icon(search);
pub const VIEWFINDER: Icon = Icon(viewfinder);
pub const MONITOR: Icon = Icon(monitor);
pub const CHECK: Icon = Icon(check);
pub const INFO: Icon = Icon(info);
pub const WINDOW: Icon = Icon(window);
pub const SUBMENU: Icon = Icon(submenu);
pub const CHEVRON_DOWN: Icon = Icon(chevron_down);
pub const CHEVRON_UP: Icon = Icon(chevron_up);
pub const TIMER: Icon = Icon(timer);
pub const RECENT: Icon = Icon(recent);
pub const GEAR: Icon = Icon(gear);
pub const REFRESH: Icon = Icon(refresh);
pub const POWER: Icon = Icon(power);
pub const SLIDERS: Icon = Icon(sliders);
pub const KEYBOARD: Icon = Icon(keyboard);
pub const FOLDER: Icon = Icon(folder);
pub const MORE: Icon = Icon(more);
pub const SPEAKER: Icon = Icon(speaker);
pub const SPEAKER_OFF: Icon = Icon(speaker_off);
pub const MICROPHONE: Icon = Icon(microphone);
pub const MICROPHONE_OFF: Icon = Icon(microphone_off);
pub const CLICKS: Icon = Icon(clicks);
pub const CLICKS_OFF: Icon = Icon(clicks_off);
pub const DIGITS: [Icon; 5] = [Icon(one), Icon(two), Icon(three), Icon(four), Icon(five)];

const QUARTER_TURN: f32 = 90.0;
const HANDLE_PER_TANGENT: f32 = 4.0 / 3.0;
const DOT_LENGTH: f32 = 0.01;

impl Icon {
    pub fn path(self) -> Option<Path> {
        let mut path = PathBuilder::new();
        (self.0)(&mut path);

        path.finish()
    }
}

fn pointer(path: &mut PathBuilder) {
    closed(
        path,
        &[at(6.0, 3.5), at(6.0, 19.0), at(10.0, 15.0), at(12.8, 21.0), at(15.4, 19.8), at(12.6, 14.0), at(18.0, 14.0)],
    );
}

fn pen(path: &mut PathBuilder) {
    closed(path, &[at(4.0, 20.0), at(4.0, 16.0), at(15.0, 5.0), at(19.0, 9.0), at(8.0, 20.0)]);
    lines(path, &[at(4.0, 16.0), at(8.0, 20.0)]);
    lines(path, &[at(12.5, 7.5), at(16.5, 11.5)]);
}

fn line(path: &mut PathBuilder) {
    lines(path, &[at(5.0, 19.0), at(19.0, 5.0)]);
}

fn arrow(path: &mut PathBuilder) {
    lines(path, &[at(5.0, 19.0), at(18.0, 6.0)]);
    lines(path, &[at(9.0, 6.0), at(18.0, 6.0), at(18.0, 15.0)]);
}

fn two_heads(path: &mut PathBuilder) {
    lines(path, &[at(5.0, 19.0), at(19.0, 5.0)]);
    lines(path, &[at(14.0, 5.0), at(19.0, 5.0), at(19.0, 10.0)]);
    lines(path, &[at(5.0, 14.0), at(5.0, 19.0), at(10.0, 19.0)]);
}

fn filled(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 5.0), at(20.0, 19.0), 2.5);
    lines(path, &[at(4.5, 12.5), at(11.5, 5.5)]);
    lines(path, &[at(7.0, 18.5), at(19.5, 6.0)]);
    lines(path, &[at(14.0, 18.5), at(19.5, 13.0)]);
}

fn rounded(path: &mut PathBuilder) {
    path.move_to(5.0, 19.0);
    path.line_to(5.0, 13.0);
    path.cubic_to(5.0, 8.6, 8.6, 5.0, 13.0, 5.0);
    path.line_to(19.0, 5.0);
}

fn square_ends(path: &mut PathBuilder) {
    closed(path, &[at(5.0, 9.5), at(19.0, 9.5), at(19.0, 14.5), at(5.0, 14.5)]);
    lines(path, &[at(6.0, 11.0), at(18.0, 11.0)]);
    lines(path, &[at(6.0, 13.0), at(18.0, 13.0)]);
}

fn rectangle(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 5.0), at(20.0, 19.0), 2.5);
}

fn ellipse(path: &mut PathBuilder) {
    let Some(oval) = Rect::from_ltrb(3.5, 5.0, 20.5, 19.0) else {
        return;
    };

    path.push_oval(oval);
}

fn submenu(path: &mut PathBuilder) {
    lines(path, &[at(10.25, 8.5), at(13.75, 12.0), at(10.25, 15.5)]);
}

fn chevron_down(path: &mut PathBuilder) {
    lines(path, &[at(7.0, 9.5), at(12.0, 14.5), at(17.0, 9.5)]);
}

fn chevron_up(path: &mut PathBuilder) {
    lines(path, &[at(7.0, 14.5), at(12.0, 9.5), at(17.0, 14.5)]);
}

fn marker(path: &mut PathBuilder) {
    closed(path, &[at(11.0, 3.8), at(18.6, 7.3), at(14.4, 16.4), at(6.8, 12.9)]);
    lines(path, &[at(6.8, 12.9), at(6.9, 16.7), at(5.4, 20.0), at(10.7, 20.0), at(11.3, 18.7), at(14.4, 16.4)]);
}

fn pixelate(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 4.0), at(20.0, 20.0), 2.5);
    lines(path, &[at(9.5, 4.0), at(9.5, 20.0)]);
    lines(path, &[at(14.5, 4.0), at(14.5, 20.0)]);
    lines(path, &[at(4.0, 9.5), at(20.0, 9.5)]);
    lines(path, &[at(4.0, 14.5), at(20.0, 14.5)]);
}

fn spotlight(path: &mut PathBuilder) {
    push_rounded(path, at(7.0, 8.0), at(17.0, 16.0), 2.0);
    lines(path, &[at(12.0, 3.0), at(12.0, 5.0)]);
    lines(path, &[at(12.0, 19.0), at(12.0, 21.0)]);
    lines(path, &[at(2.5, 12.0), at(4.5, 12.0)]);
    lines(path, &[at(19.5, 12.0), at(21.5, 12.0)]);
    lines(path, &[at(4.5, 4.5), at(5.5, 5.5)]);
    lines(path, &[at(19.5, 4.5), at(18.5, 5.5)]);
    lines(path, &[at(4.5, 19.5), at(5.5, 18.5)]);
    lines(path, &[at(19.5, 19.5), at(18.5, 18.5)]);
}

fn blur(path: &mut PathBuilder) {
    let center = at(12.0, 14.0);
    arc(path, center, 6.0, -35.0, 215.0);
    path.line_to(12.0, 3.5);
    path.close();
    arc(path, center, 3.0, 100.0, 170.0);
}

fn magnifier(path: &mut PathBuilder) {
    path.push_circle(10.5, 10.5, 6.5);
    lines(path, &[at(15.2, 15.2), at(20.5, 20.5)]);
    lines(path, &[at(8.0, 10.5), at(13.0, 10.5)]);
    lines(path, &[at(10.5, 8.0), at(10.5, 13.0)]);
}

fn round(path: &mut PathBuilder) {
    path.push_circle(12.0, 12.0, 8.0);
}

fn text(path: &mut PathBuilder) {
    lines(path, &[at(6.0, 7.0), at(6.0, 5.0), at(18.0, 5.0), at(18.0, 7.0)]);
    lines(path, &[at(12.0, 5.0), at(12.0, 19.0)]);
    lines(path, &[at(9.5, 19.0), at(14.5, 19.0)]);
}

fn text_on_plate(path: &mut PathBuilder) {
    push_rounded(path, at(3.5, 3.5), at(20.5, 20.5), 3.0);
    lines(path, &[at(8.0, 8.5), at(16.0, 8.5)]);
    lines(path, &[at(12.0, 8.5), at(12.0, 16.0)]);
}

fn hollow_text(path: &mut PathBuilder) {
    let bar = [at(4.0, 4.5), at(20.0, 4.5), at(20.0, 9.5), at(14.7, 9.5)];
    let stem = [at(14.7, 19.5), at(9.3, 19.5), at(9.3, 9.5), at(4.0, 9.5)];
    closed(path, &[bar, stem].concat());
}

fn badge(path: &mut PathBuilder) {
    path.push_circle(12.0, 12.0, 9.0);
    lines(path, &[at(10.5, 9.5), at(12.5, 8.0), at(12.5, 16.0)]);
}

fn backdrop(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 4.0), at(20.0, 20.0), 2.5);
    push_rounded(path, at(8.2, 8.5), at(15.8, 15.5), 0.8);
}

fn join(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 4.0), at(11.5, 20.0), 1.5);
    push_rounded(path, at(14.5, 4.0), at(20.0, 10.5), 1.5);
    lines(path, &[at(17.25, 14.0), at(17.25, 20.0)]);
    lines(path, &[at(14.25, 17.0), at(20.25, 17.0)]);
}

fn side_by_side(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 6.0), at(10.5, 18.0), 1.5);
    push_rounded(path, at(13.5, 6.0), at(20.0, 18.0), 1.5);
}

fn stacked(path: &mut PathBuilder) {
    push_rounded(path, at(6.0, 4.0), at(18.0, 10.5), 1.5);
    push_rounded(path, at(6.0, 13.5), at(18.0, 20.0), 1.5);
}

fn in_a_grid(path: &mut PathBuilder) {
    for (x, y) in [(4.0, 4.0), (13.5, 4.0), (4.0, 13.5), (13.5, 13.5)] {
        push_rounded(path, at(x, y), at(x + 6.5, y + 6.5), 1.5);
    }
}

fn paste(path: &mut PathBuilder) {
    lines(path, &[at(8.0, 5.0), at(6.5, 5.0)]);
    path.quad_to(4.5, 5.0, 4.5, 7.0);
    path.line_to(4.5, 18.0);
    path.quad_to(4.5, 20.0, 6.5, 20.0);
    path.line_to(17.5, 20.0);
    path.quad_to(19.5, 20.0, 19.5, 18.0);
    path.line_to(19.5, 7.0);
    path.quad_to(19.5, 5.0, 17.5, 5.0);
    path.line_to(16.0, 5.0);
    push_rounded(path, at(8.5, 3.0), at(15.5, 7.0), 1.0);
}

fn strip(path: &mut PathBuilder) {
    lines(path, &[at(5.0, 8.5), at(5.0, 6.0)]);
    path.quad_to(5.0, 4.0, 7.0, 4.0);
    path.line_to(17.0, 4.0);
    path.quad_to(19.0, 4.0, 19.0, 6.0);
    path.line_to(19.0, 8.5);
    lines(path, &[at(5.0, 15.5), at(5.0, 18.0)]);
    path.quad_to(5.0, 20.0, 7.0, 20.0);
    path.line_to(17.0, 20.0);
    path.quad_to(19.0, 20.0, 19.0, 18.0);
    path.line_to(19.0, 15.5);

    for (from, to) in [(2.5, 5.5), (8.5, 11.0), (14.0, 16.5), (19.5, 21.5)] {
        lines(path, &[at(from, 12.0), at(to, 12.0)]);
    }
}

fn scissors(path: &mut PathBuilder) {
    path.push_circle(6.5, 6.0, 3.0);
    path.push_circle(6.5, 18.0, 3.0);
    lines(path, &[at(8.6, 8.1), at(12.5, 12.0)]);
    lines(path, &[at(20.5, 4.0), at(8.6, 15.9)]);
    lines(path, &[at(15.3, 14.8), at(20.5, 20.0)]);
}

fn duplicate(path: &mut PathBuilder) {
    closed(path, &[at(9.0, 9.0), at(20.0, 9.0), at(20.0, 20.0), at(9.0, 20.0)]);
    lines(path, &[at(5.0, 15.0), at(4.0, 15.0), at(4.0, 4.0), at(15.0, 4.0), at(15.0, 5.0)]);
    lines(path, &[at(14.5, 12.0), at(14.5, 17.0)]);
    lines(path, &[at(12.0, 14.5), at(17.0, 14.5)]);
}

fn upper_piece(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 3.0), at(20.0, 11.4), 2.0);
}

fn lower_piece(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 12.6), at(20.0, 21.0), 2.0);
}

fn corner(path: &mut PathBuilder) {
    closed(path, &[at(GRID, 0.0), at(GRID, GRID), at(0.0, GRID)]);
}

fn shadowed(path: &mut PathBuilder) {
    closed(path, &[at(4.0, 4.0), at(16.0, 4.0), at(16.0, 16.0), at(4.0, 16.0)]);
    lines(path, &[at(8.5, 20.0), at(20.0, 20.0), at(20.0, 8.5)]);
}

fn tear(path: &mut PathBuilder) {
    path.move_to(3.0, 13.5);
    path.quad_to(5.25, 9.5, 7.5, 13.5);
    path.quad_to(9.75, 17.5, 12.0, 13.5);
    path.quad_to(14.25, 9.5, 16.5, 13.5);
    path.quad_to(18.75, 17.5, 21.0, 13.5);
}

fn dashed(path: &mut PathBuilder) {
    for from in [3.5, 10.75, 18.0] {
        lines(path, &[at(from, 12.0), at(from + 2.5, 12.0)]);
    }
}

fn pin(path: &mut PathBuilder) {
    lines(path, &[at(8.5, 3.0), at(15.5, 3.0)]);
    closed(path, &[at(10.0, 3.0), at(10.0, 9.0), at(6.5, 13.5), at(17.5, 13.5), at(14.0, 9.0), at(14.0, 3.0)]);
    lines(path, &[at(12.0, 13.5), at(12.0, 21.0)]);
}

fn scroll(path: &mut PathBuilder) {
    lines(path, &[at(8.0, 8.0), at(12.0, 4.0), at(16.0, 8.0)]);
    lines(path, &[at(8.0, 16.0), at(12.0, 20.0), at(16.0, 16.0)]);
    path.push_circle(12.0, 12.0, 1.5);
}

fn record(path: &mut PathBuilder) {
    push_rounded(path, at(3.0, 6.5), at(15.5, 17.5), 2.5);
    lines(path, &[at(15.5, 10.5), at(21.0, 7.5), at(21.0, 16.5), at(15.5, 13.5)]);
}

fn lock(path: &mut PathBuilder) {
    padlock_body(path);
    lines(path, &[at(8.0, 11.0), at(8.0, 8.0)]);
    arc(path, at(12.0, 8.0), 4.0, 180.0, 360.0);
    path.line_to(16.0, 11.0);
}

fn unlock(path: &mut PathBuilder) {
    padlock_body(path);
    lines(path, &[at(8.0, 11.0), at(8.0, 7.5)]);
    arc(path, at(12.0, 7.5), 4.0, 180.0, OPEN_SHACKLE_END);
}

fn padlock_body(path: &mut PathBuilder) {
    push_rounded(path, at(5.0, 11.0), at(19.0, 20.0), 2.0);
}

fn speaker(path: &mut PathBuilder) {
    closed(path, &[at(3.5, 9.5), at(7.0, 9.5), at(11.5, 5.5), at(11.5, 18.5), at(7.0, 14.5), at(3.5, 14.5)]);
    arc(path, at(11.5, 12.0), 4.5, -40.0, 40.0);
    arc(path, at(11.5, 12.0), 8.5, -42.0, 42.0);
}

fn speaker_off(path: &mut PathBuilder) {
    lines(path, &[at(4.0, 4.0), at(20.0, 20.0)]);
    lines(path, &[at(11.5, 11.5), at(11.5, 18.5), at(7.0, 14.5), at(3.5, 14.5), at(3.5, 9.5), at(6.5, 9.5)]);
    lines(path, &[at(9.6, 7.2), at(11.5, 5.5), at(11.5, 9.1)]);
    arc(path, at(11.5, 12.0), 4.5, -40.0, 0.0);
    arc(path, at(11.5, 12.0), 8.5, -42.0, 16.0);
}

fn microphone(path: &mut PathBuilder) {
    push_rounded(path, at(9.0, 3.0), at(15.0, 14.0), 3.0);
    arc(path, at(12.0, 11.0), 6.5, 180.0, 0.0);
    lines(path, &[at(12.0, 17.5), at(12.0, 21.0)]);
}

fn microphone_off(path: &mut PathBuilder) {
    lines(path, &[at(4.0, 4.0), at(20.0, 20.0)]);
    lines(path, &[at(9.0, 9.0), at(9.0, 11.0)]);
    arc(path, at(12.0, 11.0), 3.0, 180.0, 90.0);
    lines(path, &[at(15.0, 11.0), at(15.0, 6.0)]);
    arc(path, at(12.0, 6.0), 3.0, 0.0, -155.0);
    arc(path, at(12.0, 11.0), 6.5, 180.0, 65.0);
    arc(path, at(12.0, 11.0), 6.5, 0.0, 25.0);
    lines(path, &[at(12.0, 17.5), at(12.0, 21.0)]);
}

fn clicks(path: &mut PathBuilder) {
    closed(path, &[at(9.5, 9.5), at(14.0, 20.5), at(16.0, 16.0), at(20.5, 14.0)]);
    lines(path, &[at(5.0, 5.0), at(6.8, 6.8)]);
    lines(path, &[at(10.5, 3.0), at(10.5, 5.2)]);
    lines(path, &[at(3.0, 10.5), at(5.2, 10.5)]);
}

fn clicks_off(path: &mut PathBuilder) {
    lines(path, &[at(4.0, 4.0), at(20.0, 20.0)]);
    lines(path, &[at(13.5, 9.6), at(20.5, 12.6), at(18.3, 13.9)]);
    lines(path, &[at(10.0, 13.2), at(14.0, 21.2), at(15.2, 17.8)]);
    lines(path, &[at(10.5, 3.0), at(10.5, 5.2)]);
    lines(path, &[at(3.0, 10.5), at(5.2, 10.5)]);
}

fn stop(path: &mut PathBuilder) {
    push_rounded(path, at(6.0, 6.0), at(18.0, 18.0), 2.5);
}

fn pause(path: &mut PathBuilder) {
    lines(path, &[at(9.5, 6.5), at(9.5, 17.5)]);
    lines(path, &[at(14.5, 6.5), at(14.5, 17.5)]);
}

fn resume(path: &mut PathBuilder) {
    closed(path, &[at(8.5, 6.5), at(17.5, 12.0), at(8.5, 17.5)]);
}

fn previous_frame(path: &mut PathBuilder) {
    chevron_against_a_bar(path, |x| x);
}

fn next_frame(path: &mut PathBuilder) {
    chevron_against_a_bar(path, |x| GRID - x);
}

fn chevron_against_a_bar(path: &mut PathBuilder, x: impl Fn(f32) -> f32) {
    lines(path, &[at(x(16.3), 5.15), at(x(8.6), 12.0), at(x(16.3), 18.85)]);
    lines(path, &[at(x(4.3), 5.15), at(x(4.3), 18.85)]);
}

fn undo(path: &mut PathBuilder) {
    turning_arrow(path, |x| x);
}

fn redo(path: &mut PathBuilder) {
    turning_arrow(path, |x| GRID - x);
}

fn turning_arrow(path: &mut PathBuilder, x: impl Fn(f32) -> f32) {
    lines(path, &[at(x(9.0), 14.0), at(x(5.0), 10.0), at(x(9.0), 6.0)]);
    path.move_to(x(5.0), 10.0);
    path.line_to(x(15.0), 10.0);
    path.cubic_to(x(17.5), 10.0, x(19.5), 12.0, x(19.5), 14.5);
    path.cubic_to(x(19.5), 17.0, x(17.5), 19.0, x(15.0), 19.0);
    path.line_to(x(11.0), 19.0);
}

fn copy(path: &mut PathBuilder) {
    lines(path, &[at(16.0, 8.0), at(16.0, 4.0), at(4.0, 4.0), at(4.0, 16.0), at(8.0, 16.0)]);
    push_rounded(path, at(8.0, 8.0), at(20.0, 20.0), 2.0);
}

fn copy_text(path: &mut PathBuilder) {
    lines(path, &[at(4.0, 8.0), at(4.0, 4.0), at(8.0, 4.0)]);
    lines(path, &[at(16.0, 4.0), at(20.0, 4.0), at(20.0, 8.0)]);
    lines(path, &[at(20.0, 16.0), at(20.0, 20.0), at(16.0, 20.0)]);
    lines(path, &[at(8.0, 20.0), at(4.0, 20.0), at(4.0, 16.0)]);
    lines(path, &[at(8.0, 9.5), at(16.0, 9.5)]);
    lines(path, &[at(8.0, 14.5), at(13.0, 14.5)]);
}

fn link(path: &mut PathBuilder) {
    path.move_to(10.0, 14.0);
    path.cubic_to(11.57, 15.57, 14.13, 15.57, 15.7, 14.0);
    path.line_to(19.0, 10.7);
    path.cubic_to(20.57, 9.13, 20.57, 6.57, 19.0, 5.0);
    path.cubic_to(17.43, 3.43, 14.87, 3.43, 13.3, 5.0);
    path.line_to(12.0, 6.3);
    path.move_to(14.0, 10.0);
    path.cubic_to(12.43, 8.43, 9.87, 8.43, 8.3, 10.0);
    path.line_to(5.0, 13.3);
    path.cubic_to(3.43, 14.87, 3.43, 17.43, 5.0, 19.0);
    path.cubic_to(6.57, 20.57, 9.13, 20.57, 10.7, 19.0);
    path.line_to(12.0, 17.7);
}

fn payment(path: &mut PathBuilder) {
    closed(path, &[at(12.0, 3.5), at(20.5, 12.0), at(12.0, 20.5), at(3.5, 12.0)]);
    lines(path, &[at(8.0, 8.0), at(12.0, 12.0), at(16.0, 8.0)]);
    lines(path, &[at(8.0, 16.0), at(12.0, 12.0), at(16.0, 16.0)]);
}

fn warning(path: &mut PathBuilder) {
    closed(path, &[at(12.0, 4.0), at(21.0, 19.5), at(3.0, 19.5)]);
    lines(path, &[at(12.0, 10.0), at(12.0, 14.5)]);
    lines(path, &[at(12.0, 17.0), at(12.0, 17.0 + DOT_LENGTH)]);
}

fn trash(path: &mut PathBuilder) {
    lines(path, &[at(4.5, 7.0), at(19.5, 7.0)]);
    lines(path, &[at(10.0, 7.0), at(10.0, 5.0), at(14.0, 5.0), at(14.0, 7.0)]);
    path.move_to(6.5, 7.0);
    path.line_to(6.5, 18.0);
    path.quad_to(6.5, 20.0, 8.5, 20.0);
    path.line_to(15.5, 20.0);
    path.quad_to(17.5, 20.0, 17.5, 18.0);
    path.line_to(17.5, 7.0);
    lines(path, &[at(10.5, 11.0), at(10.5, 16.0)]);
    lines(path, &[at(13.5, 11.0), at(13.5, 16.0)]);
}

fn search(path: &mut PathBuilder) {
    path.push_circle(11.0, 11.0, 6.0);
    lines(path, &[at(16.0, 16.0), at(20.0, 20.0)]);
}

fn minus(path: &mut PathBuilder) {
    lines(path, &[at(6.0, 12.0), at(18.0, 12.0)]);
}

fn plus(path: &mut PathBuilder) {
    minus(path);
    lines(path, &[at(12.0, 6.0), at(12.0, 18.0)]);
}

fn save(path: &mut PathBuilder) {
    closed(path, &[at(4.0, 4.0), at(16.0, 4.0), at(20.0, 8.0), at(20.0, 20.0), at(4.0, 20.0)]);
    lines(path, &[at(8.0, 4.0), at(8.0, 8.0), at(15.0, 8.0), at(15.0, 4.0)]);
    path.push_circle(12.0, 14.5, 2.5);
}

fn folder(path: &mut PathBuilder) {
    path.move_to(3.0, 17.0);
    path.line_to(3.0, 7.5);
    path.quad_to(3.0, 5.5, 5.0, 5.5);
    path.line_to(9.0, 5.5);
    path.line_to(11.0, 8.0);
    path.line_to(19.0, 8.0);
    path.quad_to(21.0, 8.0, 21.0, 10.0);
    path.line_to(21.0, 17.0);
    path.quad_to(21.0, 19.0, 19.0, 19.0);
    path.line_to(5.0, 19.0);
    path.quad_to(3.0, 19.0, 3.0, 17.0);
    path.close();
}

fn maximize(path: &mut PathBuilder) {
    closed(path, &[at(6.0, 6.0), at(18.0, 6.0), at(18.0, 18.0), at(6.0, 18.0)]);
}

fn restore(path: &mut PathBuilder) {
    closed(path, &[at(6.0, 9.0), at(15.0, 9.0), at(15.0, 18.0), at(6.0, 18.0)]);
    lines(path, &[at(9.0, 9.0), at(9.0, 6.0), at(18.0, 6.0), at(18.0, 15.0), at(15.0, 15.0)]);
}

fn close(path: &mut PathBuilder) {
    lines(path, &[at(6.0, 6.0), at(18.0, 18.0)]);
    lines(path, &[at(18.0, 6.0), at(6.0, 18.0)]);
}

fn more(path: &mut PathBuilder) {
    path.push_circle(6.0, 12.0, 1.0);
    path.push_circle(12.0, 12.0, 1.0);
    path.push_circle(18.0, 12.0, 1.0);
}

fn viewfinder(path: &mut PathBuilder) {
    lines(path, &[at(6.0, 9.6), at(6.0, 6.0), at(9.6, 6.0)]);
    lines(path, &[at(14.4, 6.0), at(18.0, 6.0), at(18.0, 9.6)]);
    lines(path, &[at(18.0, 14.4), at(18.0, 18.0), at(14.4, 18.0)]);
    lines(path, &[at(9.6, 18.0), at(6.0, 18.0), at(6.0, 14.4)]);
    path.push_circle(12.0, 12.0, 1.0);
}

fn check(path: &mut PathBuilder) {
    lines(path, &[at(5.0, 12.5), at(10.0, 17.5), at(19.0, 7.5)]);
}

fn info(path: &mut PathBuilder) {
    path.push_circle(12.0, 12.0, 8.0);
    lines(path, &[at(12.0, 11.5), at(12.0, 16.0)]);
    lines(path, &[at(12.0, 8.2), at(12.0, 8.2 + DOT_LENGTH)]);
}

fn monitor(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 5.0), at(20.0, 16.0), 1.5);
    lines(path, &[at(12.0, 16.0), at(12.0, 19.5)]);
    lines(path, &[at(8.5, 19.5), at(15.5, 19.5)]);
}

fn window(path: &mut PathBuilder) {
    push_rounded(path, at(4.0, 5.0), at(20.0, 19.0), 2.0);
    lines(path, &[at(4.0, 9.5), at(20.0, 9.5)]);
}

fn timer(path: &mut PathBuilder) {
    path.push_circle(12.0, 13.5, 7.0);
    lines(path, &[at(12.0, 10.0), at(12.0, 13.5), at(14.5, 15.0)]);
    lines(path, &[at(10.0, 3.0), at(14.0, 3.0)]);
    lines(path, &[at(12.0, 3.0), at(12.0, 6.5)]);
}

fn recent(path: &mut PathBuilder) {
    arc(path, at(12.0, 12.0), 7.5, 180.0, -135.0);
    path.line_to(4.5, 9.0);
    lines(path, &[at(4.5, 4.5), at(4.5, 9.0), at(9.0, 9.0)]);
    lines(path, &[at(12.0, 8.0), at(12.0, 12.0), at(14.5, 14.0)]);
}

fn pipette(path: &mut PathBuilder) {
    lines(path, &[at(10.5, 7.5), at(16.5, 13.5)]);
    arc(path, at(17.5, 6.5), 2.121, -135.0, 45.0);
    path.line_to(15.0, 12.0);
    lines(path, &[at(16.0, 5.0), at(5.5, 15.5), at(4.5, 19.5), at(8.5, 18.5), at(15.0, 12.0)]);
}

fn refresh(path: &mut PathBuilder) {
    arc(path, at(12.0, 12.0), 7.5, 200.0, 330.0);
    lines(path, &[at(18.5, 3.75), at(18.5, 8.25), at(14.0, 8.25)]);
    arc(path, at(12.0, 12.0), 7.5, 20.0, 150.0);
    lines(path, &[at(5.5, 20.25), at(5.5, 15.75), at(10.0, 15.75)]);
}

fn gear(path: &mut PathBuilder) {
    path.push_circle(12.0, 12.0, 6.5);
    path.push_circle(12.0, 12.0, 2.5);
    lines(path, &[at(12.0, 2.5), at(12.0, 5.5)]);
    lines(path, &[at(12.0, 18.5), at(12.0, 21.5)]);
    lines(path, &[at(2.5, 12.0), at(5.5, 12.0)]);
    lines(path, &[at(18.5, 12.0), at(21.5, 12.0)]);
    lines(path, &[at(5.3, 5.3), at(7.4, 7.4)]);
    lines(path, &[at(16.6, 16.6), at(18.7, 18.7)]);
    lines(path, &[at(18.7, 5.3), at(16.6, 7.4)]);
    lines(path, &[at(7.4, 16.6), at(5.3, 18.7)]);
}

fn power(path: &mut PathBuilder) {
    lines(path, &[at(12.0, 3.0), at(12.0, 11.0)]);
    arc(path, at(12.0, 13.0), 7.0, 225.0, -45.0);
}

fn one(path: &mut PathBuilder) {
    lines(path, &[at(9.5, 7.5), at(12.5, 5.0), at(12.5, 19.0)]);
}

fn two(path: &mut PathBuilder) {
    path.move_to(8.5, 8.5);
    path.quad_to(8.5, 5.0, 12.0, 5.0);
    path.quad_to(15.5, 5.0, 15.5, 8.5);
    path.quad_to(15.5, 11.0, 12.0, 14.0);
    path.line_to(8.5, 19.0);
    path.line_to(15.5, 19.0);
}

fn three(path: &mut PathBuilder) {
    path.move_to(8.5, 6.5);
    path.quad_to(10.0, 5.0, 12.0, 5.0);
    path.quad_to(15.5, 5.0, 15.5, 8.4);
    path.quad_to(15.5, 11.8, 11.5, 11.8);
    path.quad_to(16.0, 11.8, 16.0, 15.4);
    path.quad_to(16.0, 19.0, 12.0, 19.0);
    path.quad_to(10.0, 19.0, 8.5, 17.5);
}

fn four(path: &mut PathBuilder) {
    lines(path, &[at(13.5, 19.0), at(13.5, 5.0), at(8.0, 14.5), at(16.0, 14.5)]);
}

fn five(path: &mut PathBuilder) {
    lines(path, &[at(15.5, 5.0), at(9.0, 5.0), at(8.5, 11.3)]);
    path.quad_to(10.0, 10.3, 12.0, 10.3);
    path.quad_to(16.0, 10.3, 16.0, 14.6);
    path.quad_to(16.0, 19.0, 12.0, 19.0);
    path.quad_to(10.0, 19.0, 8.5, 17.5);
}

fn sliders(path: &mut PathBuilder) {
    lines(path, &[at(4.0, 7.0), at(14.0, 7.0)]);
    lines(path, &[at(18.0, 7.0), at(20.0, 7.0)]);
    lines(path, &[at(4.0, 17.0), at(6.0, 17.0)]);
    lines(path, &[at(10.0, 17.0), at(20.0, 17.0)]);
    path.push_circle(16.0, 7.0, 2.0);
    path.push_circle(8.0, 17.0, 2.0);
}

fn keyboard(path: &mut PathBuilder) {
    push_rounded(path, at(3.0, 6.0), at(21.0, 18.0), 2.0);

    for x in [8.0, 12.0, 16.0] {
        lines(path, &[at(x, 10.0), at(x + DOT_LENGTH, 10.0)]);
    }

    lines(path, &[at(8.0, 14.0), at(16.0, 14.0)]);
}

fn at(x: f32, y: f32) -> Vector {
    Vector { x, y }
}

fn lines(path: &mut PathBuilder, points: &[Vector]) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };

    path.move_to(first.x, first.y);

    for point in rest {
        path.line_to(point.x, point.y);
    }
}

fn closed(path: &mut PathBuilder, points: &[Vector]) {
    lines(path, points);
    path.close();
}

fn arc(path: &mut PathBuilder, center: Vector, radius: f32, from: f32, to: f32) {
    let pieces = ((to - from).abs() / QUARTER_TURN).ceil().max(1.0);
    let step = (to - from) / pieces;
    let reach = radius * HANDLE_PER_TANGENT * (step.to_radians() / 4.0).tan();
    let start = on_circle(center, radius, from);
    path.move_to(start.x, start.y);

    for piece in 0..pieces as u32 {
        let (begin, end) = (from + step * piece as f32, from + step * (piece + 1) as f32);
        let (leaving, arriving) = (handle(center, radius, begin, reach), handle(center, radius, end, -reach));
        let target = on_circle(center, radius, end);
        path.cubic_to(leaving.x, leaving.y, arriving.x, arriving.y, target.x, target.y);
    }
}

fn on_circle(center: Vector, radius: f32, degrees: f32) -> Vector {
    let (sine, cosine) = degrees.to_radians().sin_cos();

    at(center.x + radius * cosine, center.y + radius * sine)
}

fn handle(center: Vector, radius: f32, degrees: f32, reach: f32) -> Vector {
    let point = on_circle(center, radius, degrees);
    let (sine, cosine) = degrees.to_radians().sin_cos();

    at(point.x - reach * sine, point.y + reach * cosine)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 73] = [
        SCISSORS,
        JOIN,
        SIDE_BY_SIDE,
        STACKED,
        IN_A_GRID,
        PASTE,
        STRIP,
        DUPLICATE,
        SHADOWED,
        TEAR,
        DASHED,
        SPEAKER,
        SPEAKER_OFF,
        MICROPHONE,
        MICROPHONE_OFF,
        CLICKS,
        CLICKS_OFF,
        SCROLL,
        PAUSE,
        RESUME,
        RECORD,
        LOCK,
        UNLOCK,
        STOP,
        TEXT_ON_PLATE,
        HOLLOW_TEXT,
        CHECK,
        INFO,
        MONITOR,
        WINDOW,
        PIN,
        PEN,
        LINE,
        ARROW,
        RECTANGLE,
        ELLIPSE,
        MARKER,
        PIXELATE,
        SPOTLIGHT,
        BLUR,
        MAGNIFIER,
        ROUND,
        TEXT,
        BADGE,
        BACKDROP,
        UNDO,
        REDO,
        PREVIOUS_FRAME,
        NEXT_FRAME,
        PIPETTE,
        COPY,
        COPY_TEXT,
        SAVE,
        CLOSE,
        VIEWFINDER,
        TRASH,
        MINUS,
        PLUS,
        SUBMENU,
        CHEVRON_DOWN,
        CHEVRON_UP,
        TIMER,
        RECENT,
        GEAR,
        POWER,
        SLIDERS,
        KEYBOARD,
        FOLDER,
        DIGITS[0],
        DIGITS[1],
        DIGITS[2],
        DIGITS[3],
        DIGITS[4],
    ];

    #[test]
    fn every_icon_keeps_its_stroke_inside_the_grid() {
        let margin = STROKE_WIDTH / 2.0;

        for icon in ALL {
            let bounds = icon.path().unwrap().bounds();

            assert!(bounds.left() >= margin && bounds.top() >= margin);
            assert!(bounds.right() <= GRID - margin && bounds.bottom() <= GRID - margin);
        }
    }
}
