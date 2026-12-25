mod cuts;
mod joins;
mod notices;
mod reading;
mod searching;

use std::rc::Rc;

pub use joins::WantedCapture;
use notices::Hints;

use super::{
    backdrop_panel::{BackdropChrome, BackdropLook, BackdropPanel, BackdropPart},
    bar::Bar,
    bar_hover::{BarHover, Hovered},
    carrying::{Carry, JoinedChrome},
    chrome::{self, Chrome, ChromeText, Guide, LABEL_TEXT_HEIGHT, Label, Loupe, TypingChrome},
    code_chip::{ChipLook, CodeChip},
    code_spots::{CodeSpots, FoundCode},
    color_panel::{ColorChrome, ColorLook, ColorPanel, ColorPart},
    cutting::{CutChrome, Cutting},
    element_search::ElementSearch,
    gathering::{Gathering, toggled, touched_by},
    join_panel::{JoinChrome, JoinPanel},
    loupe::loupe_at,
    notice::Notices,
    picking::{Grab, Picking},
    picture_map::Mark,
    ports::{ElementFinder, TextMeasure},
    private_spots::{DataSearch, HIDING, PrivateSpots, spot_clicked},
    recent_areas::{Recalled, RecentAreas, on_screen},
    size_form::{BadgeButton, FormLook, SizeBadge, SizeForm},
    text_card::TextCard,
    text_editing::{TextEditing, TextPart},
    text_preview::TextPreview,
    tips::{blocked_tip, tip_text, with_others_like, with_shift_hint},
    toolbar_view::ToolbarView,
    viewport::Viewport,
    window_targets::WindowTargets,
};
use crate::domain::{
    assembly::{Assembly, Reassembled},
    backdrop::{Backdrop, Dial},
    click_away::{CLICK_SLOP, TOOLS_THAT_LET_GO_FIRST, waits_for_a_drag},
    code_content::CodeContent,
    cut_away::CutAway,
    drawing_sizes::{self, badge_diameter, preset_thickness, wheeled_thickness},
    exact_size::placed,
    gaps::gaps,
    geometry::{Monitor, Point, Rect, Scale, Size},
    input::{Cursor, Key, Modifiers},
    joint::{Joint, Piece},
    layers::{Layer, Layers},
    magnet::Magnet,
    paper::paper_around,
    picture::Drawings,
    qr::QrCode,
    selection::{
        Adjustable, Croppable, Drag, Handle, Selecting, handle_at, handle_points, handle_squares, label_origin,
        square_around,
    },
    shapes::{
        Backing, Badge, Color, Extra, Font, Ink, Measures, PALETTE, Shape, Stage, Stroke, Text, Thickening, Tool, unlit,
    },
    spine::Spine,
    styles::{Style, StyleChange},
    texts::Texts,
    toolbar::{Anchor, Button, Floating, LastChoices, Layout, Place, Placement, Subject},
};

type DraggedArea = fn(Drag, Point, Rect) -> Rect;
type PulledArea = fn(&CaptureSession, Drag, Rect) -> Rect;
type PickedEnd = fn(&dyn Shape, usize, Point) -> Point;
type PickedPointer = fn(&dyn Shape, Point) -> Point;
type StrokeMove = fn(&mut dyn Shape, Point) -> Rect;
type ChosenPlace = fn(usize, usize) -> usize;
type KeptStep = fn(&mut Layers, Reassembled, Option<Rect>);

const GRIP_REACH: i32 = 6;
const MAGNET_REACH: i32 = 6;
const HANDLE_SIZE: i32 = 8;
const TEXT_MARGIN: i32 = 16;
const CARET_WIDTH: i32 = 2;
const CARET_INSET_SHARE: i32 = 12;
const CARD_EDGE: i32 = 2;
const PANEL_TIP_GAP: i32 = 6;
const PULL_HANDLE_SIZE: i32 = 12;
const WINDOW_OUTLINE_REACH: i32 = 2;
const LABEL_GAP: i32 = 10;
const FIXED_LINE: i32 = 1;
const HIT_SLOP: i32 = 4;
const OUTLINE_GAP: i32 = 4;
const PRIVATE_GAP: i32 = 4;
const CODE_GAP: i32 = 8;
const DRAGGED_AREAS: [DraggedArea; 2] = [Drag::selection, Drag::proportional];
const PULLED_AREAS: [PulledArea; 2] = [|_, _, area| area, CaptureSession::pulled];
const STROKE_MOVES: [StrokeMove; 2] = [|stroke, at| stroke.extend(at), |stroke, at| stroke.extend_straight(at)];
const PICKED_ENDS: [PickedEnd; 2] = [|_, _, at| at, |shape, end, at| shape.constrained_end(end, at)];
const PICKED_POINTERS: [PickedPointer; 2] = [|_, at| at, |shape, at| shape.constrained(at)];
const PICKED_NUDGES: [i32; 2] = [1, 10];
const DUPLICATE_OFFSET: i32 = 12;
const TAB_STEPS: [isize; 2] = [1, -1];
const CHOSEN_IN_FRONT: ChosenPlace = |all, chosen| all - chosen;
const CHOSEN_BEHIND: ChosenPlace = |_, _| 0;
const ONE_PIXEL: Size = Size { width: 1, height: 1 };
const FORM_SHADOW: i32 = 12;
const GUIDE_RUN: i32 = 48;
const GUIDE_LABEL_OFFSET: i32 = 16;
const GUIDE_REACH: i32 = 3;

const TOOL_KEYS: [(Key, Tool); 14] = [
    (Key::V, Tool::Select),
    (Key::P, Tool::Stroke(Stroke::Pen)),
    (Key::L, Tool::Stroke(Stroke::Line)),
    (Key::A, Tool::Stroke(Stroke::Arrow)),
    (Key::R, Tool::Stroke(Stroke::Rectangle)),
    (Key::E, Tool::Stroke(Stroke::Ellipse)),
    (Key::M, Tool::Stroke(Stroke::Marker)),
    (Key::X, Tool::Stroke(Stroke::Pixelate)),
    (Key::S, Tool::Stroke(Stroke::Spotlight)),
    (Key::B, Tool::Stroke(Stroke::Blur)),
    (Key::Z, Tool::Stroke(Stroke::Magnifier)),
    (Key::T, Tool::Text),
    (Key::N, Tool::Badge),
    (Key::K, Tool::Strip),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Cancel,
    Copy,
    CopyText,
    Save,
    Pin,
    Scroll,
    Record,
    CopyColor,
    CopyCode,
    OpenLink,
}

impl Ending {
    pub fn shows_drawings(self) -> bool {
        !matches!(self, Ending::CopyColor)
    }

    pub fn keeps_drawings(self) -> bool {
        matches!(self, Ending::Copy | Ending::Save | Ending::Pin)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Continue,
    Finish(Ending),
}

#[derive(Default, PartialEq)]
struct ShownPrivacy {
    outlines: Vec<Rect>,
    search: Option<DataSearch>,
}

#[derive(Default)]
struct ShownBackdrop {
    panel: Option<BackdropChrome>,
    dressed: Option<(Backdrop, Rect)>,
}

#[derive(Default, PartialEq)]
struct ShownCodes {
    outlines: Vec<Rect>,
    chip: Option<CodeChip>,
}

pub struct CaptureSession {
    bounds: Rect,
    viewport: Viewport,
    scale: Scale,
    monitors: Vec<Monitor>,
    monitor: Option<Monitor>,
    text_measure: Rc<dyn TextMeasure>,
    chrome_measure: Rc<dyn TextMeasure>,
    texts: &'static Texts,
    selection: Option<Rect>,
    selecting: Box<dyn Selecting>,
    recent: RecentAreas,
    targets: WindowTargets,
    hovered_window: Option<Rect>,
    pointer: Option<Point>,
    shows_loupe: bool,
    shown_loupe: Option<Loupe>,
    privacy: PrivateSpots,
    shown_privacy: ShownPrivacy,
    codes: CodeSpots,
    shown_codes: ShownCodes,
    text: TextPreview,
    shown_text: Option<TextCard>,
    is_measuring: bool,
    measures: Option<Measures>,
    is_veiled: bool,
    drag: Option<Drag>,
    tool: Option<Tool>,
    layers: Layers,
    picking: Picking,
    gathering: Gathering,
    stroke: Option<Box<dyn Shape>>,
    waiting_for_a_drag: Option<Point>,
    lets_go_first: &'static [Tool],
    is_straightening: bool,
    pull_shown: Vec<Rect>,
    typing: TextEditing,
    choices: LastChoices,
    bar_hover: BarHover,
    size_form: SizeForm,
    color_panel: ColorPanel,
    shown_colors: Option<ColorChrome>,
    backdrop_panel: BackdropPanel,
    is_panel_tip_shown: bool,
    is_crop_tip_shown: bool,
    shown_backdrop: ShownBackdrop,
    cutting: Cutting,
    shown_cut: Option<CutChrome>,
    shown_assembly: Assembly,
    join_panel: JoinPanel,
    shown_join: Option<JoinChrome>,
    carry: Option<Carry>,
    shown_joined: Option<JoinedChrome>,
    flat_source: Option<usize>,
    wanted_capture: Option<WantedCapture>,
    wanted_pixel: Option<Point>,
    is_area_locked: bool,
    records_when_picked: bool,
    notices: Notices,
    hints: Hints,
    is_only_here: bool,
    leaves_once_kept: bool,
    is_on_a_pin: bool,
    is_whole_size_told: bool,
    has_paper: bool,
    bar: Bar,
    dirty: Vec<Rect>,
    dirty_on_window: Vec<Rect>,
}

impl CaptureSession {
    pub fn new(bounds: Rect, scale: Scale, text_measure: Rc<dyn TextMeasure>, chrome: ChromeText) -> CaptureSession {
        let bar = Bar::new(scale, &chrome);

        CaptureSession {
            bounds,
            viewport: Viewport::new(bounds.size(), bounds, scale),
            scale,
            monitors: Vec::new(),
            monitor: None,
            text_measure: Rc::clone(&text_measure),
            chrome_measure: chrome.measure,
            texts: chrome.texts,
            selection: None,
            selecting: Box::new(Adjustable),
            recent: RecentAreas::default(),
            targets: WindowTargets::default(),
            hovered_window: None,
            pointer: None,
            shows_loupe: true,
            shown_loupe: None,
            privacy: PrivateSpots::default(),
            shown_privacy: ShownPrivacy::default(),
            codes: CodeSpots::default(),
            shown_codes: ShownCodes::default(),
            text: TextPreview::default(),
            shown_text: None,
            is_measuring: false,
            measures: None,
            is_veiled: false,
            drag: None,
            tool: None,
            layers: Layers::default(),
            picking: Picking::default(),
            gathering: Gathering::default(),
            stroke: None,
            waiting_for_a_drag: None,
            lets_go_first: TOOLS_THAT_LET_GO_FIRST,
            is_straightening: false,
            pull_shown: Vec::new(),
            typing: TextEditing::new(text_measure),
            choices: LastChoices::default(),
            bar_hover: BarHover::default(),
            size_form: SizeForm::default(),
            color_panel: ColorPanel::default(),
            shown_colors: None,
            backdrop_panel: BackdropPanel::default(),
            is_panel_tip_shown: false,
            is_crop_tip_shown: false,
            shown_backdrop: ShownBackdrop::default(),
            cutting: Cutting::default(),
            shown_cut: None,
            shown_assembly: Assembly::default(),
            join_panel: JoinPanel::default(),
            shown_join: None,
            carry: None,
            shown_joined: None,
            flat_source: None,
            wanted_capture: None,
            wanted_pixel: None,
            is_area_locked: false,
            records_when_picked: false,
            notices: Notices::default(),
            hints: Hints::default(),
            is_only_here: false,
            leaves_once_kept: false,
            is_on_a_pin: false,
            is_whole_size_told: false,
            has_paper: false,
            bar,
            dirty: Vec::new(),
            dirty_on_window: Vec::new(),
        }
    }

    pub fn preselect(&mut self, area: Rect) {
        self.select(self.on_screen(area));
        let started = Layers::starting_with(self.layers.shapes().to_vec(), self.chosen_area(), self.layers.backdrop());
        self.layers = started.starting_as(self.layers.assembly().clone());
    }

    pub fn draw_on_a_pin(&mut self) {
        self.is_on_a_pin = true;
        self.draw_on_a_page();
        self.selecting = Box::new(Croppable);
    }

    pub fn keep_windows(&mut self, windows: impl IntoIterator<Item = Rect>) {
        let on_screen = windows.into_iter().filter_map(|window| self.on_screen(window)).collect();
        self.targets.keep_windows(on_screen);
    }

    pub fn find_elements_with(&mut self, finder: Rc<dyn ElementFinder>, to_screen: Point) {
        self.targets.search_with(ElementSearch::new(finder, to_screen));
    }

    pub fn receive_element(&mut self) {
        if self.targets.receive() {
            self.light_under_pointer();
        }
    }

    pub fn is_looking_for_element(&self) -> bool {
        self.targets.is_waiting()
    }

    pub fn show_codes_with(&mut self, strong: Rc<dyn TextMeasure>) {
        self.codes.show_with(strong);
    }

    pub fn area_with_codes(&mut self) -> Option<Rect> {
        self.coded_area().and_then(|area| self.codes.ask_about(area))
    }

    pub fn receive_codes(&mut self, codes: Vec<QrCode>) {
        let Some(strong) = self.codes.strong() else {
            return;
        };

        let look = ChipLook {
            scale: self.scale,
            plain: self.chrome_measure.as_ref(),
            strong: strong.as_ref(),
            texts: self.texts,
        };

        self.codes.receive(codes, |content| look.chip(content));
    }

    pub fn taken_code(&self, ending: Ending) -> Option<String> {
        let code = self.told_code()?;

        match (ending, &code.content) {
            (Ending::CopyCode, _) => Some(code.text.clone()),
            (Ending::OpenLink, CodeContent::Link(link)) => Some(link.address.clone()),
            _ => None,
        }
    }

    pub fn start_measuring(&mut self) {
        self.is_measuring = true;
    }

    pub fn stop_measuring(&mut self) {
        self.is_measuring = false;
    }

    pub fn measures(&self) -> impl Iterator<Item = &(dyn Shape + 'static)> {
        self.measures.iter().map(|measures| measures as &(dyn Shape + 'static))
    }

    pub fn lit_area(&self) -> Option<Rect> {
        self.lit_window().or(self.taken_area())
    }

    pub fn turn_off_loupe(&mut self) {
        self.shows_loupe = false;
    }

    pub fn draw_on_a_page(&mut self) {
        self.is_whole_size_told = true;
        self.is_only_here = !self.is_on_a_pin;
        self.stand_the_tools_in_a_column();
    }

    fn stand_the_tools_in_a_column(&mut self) {
        let spine = Spine::new(self.scale);
        self.place_toolbar(|bar| bar.at(Box::new(spine)));
    }

    pub fn draw_on_the_picture(&mut self, drawings: Drawings) {
        self.has_paper = drawings.grows;
        let whole = Joint::of(Piece { from: self.bounds, ..Piece::default() });
        let joint = drawings.joint.filter(|joint| joint.laid().size == self.bounds.size()).unwrap_or(whole);
        let started = Layers::starting_with(drawings.shapes, self.chosen_area(), drawings.backdrop);
        self.layers = started.starting_as(Assembly::of(joint));
        self.shown_assembly = self.layers.assembly().clone();
    }

    pub fn finished_drawings(&mut self) -> Drawings {
        self.finish_editing();

        Drawings {
            shapes: self.layers.shapes().to_vec(),
            grows: self.has_paper,
            backdrop: self.layers.backdrop(),
            joint: self.layers.assembly().settled(),
        }
    }

    pub fn drawings_over(&self, area: Rect) -> Drawings {
        let kept = area.intersection(self.bounds).unwrap_or(area);
        let measure = |text: &str, height| self.text_measure.measure(text, height);
        let by = kept.origin().opposite();

        let backdrop = self.layers.backdrop();
        let shown = backdrop.map_or(area, |backdrop| backdrop.canvas(area));

        let visible = self.shapes().filter(|shape| shape.is_visible()).filter(|shape| is_needed_in(shown, *shape));
        let moved = visible.map(|shape| Layer::from(shape.reshaped(shape.bounds().translated(by), &measure)));
        let shapes: Vec<Layer> = moved.collect();
        let picture = Rect::sized(Point::default(), kept.size());
        let paper = paper_around(picture, shapes.iter().map(Rc::as_ref), self.scale);

        Drawings {
            shapes,
            grows: backdrop.is_some() || paper == area.translated(by),
            backdrop,
            joint: self.layers.assembly().settled().filter(|_| kept == self.bounds),
        }
    }

    pub fn cut_away(&self, area: Option<Rect>) -> Option<CutAway> {
        let assembly = self.layers.assembly();

        if area.is_none() && !assembly.has_cuts() {
            return None;
        }

        let area = area.unwrap_or(self.bounds);
        let shown = self.layers.backdrop().map_or(area, |backdrop| backdrop.canvas(area));
        let is_left_out = |shape: &&Layer| shape.is_visible() && !is_needed_in(shown, shape.as_ref());

        Some(CutAway {
            corner: area.intersection(self.bounds).unwrap_or(area).origin(),
            left_out: self.layers.shapes().iter().filter(is_left_out).cloned().collect(),
            assembly: assembly.clone(),
        })
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn place_toolbar(&mut self, arrange: impl FnOnce(Bar) -> Bar) {
        self.bar = arrange(self.new_bar());
    }

    pub fn is_saved(&self) -> bool {
        self.layers.is_saved()
    }

    pub fn is_rearranged(&self) -> bool {
        !self.layers.assembly().is_as_it_came()
    }

    pub fn look_through(&mut self, viewport: Viewport) {
        self.viewport = viewport;
    }

    pub fn move_to_stage(&mut self, viewport: Viewport) {
        self.show_notice(None);
        self.look_through(viewport);
    }

    pub fn lose_pointer(&mut self) {
        self.pointer = None;
        self.set_hover(None);
        self.forget_hover();
        self.color_panel.hover(None);
        self.backdrop_panel.hover(None);
        self.join_panel.hover(None);
        self.hover_the_notice(None);
    }

    pub fn takes_the_wheel(&self) -> bool {
        self.hovered_dial().is_some()
            || self.is_over_the_gap()
            || self.picking.picked().is_some()
            || !self.gathering.is_empty()
            || self.typing.is_typing()
    }

    pub fn keep_monitors(&mut self, monitors: Vec<Monitor>) {
        self.monitors = monitors;
    }

    pub fn scale(&self) -> Scale {
        self.scale
    }

    pub fn keep_recent_areas(&mut self, areas: Vec<Rect>) {
        self.recent.keep(areas);
    }

    pub fn keep_choices(&mut self, choices: LastChoices) {
        self.choices = choices;
    }

    pub fn choices(&self) -> LastChoices {
        self.choices
    }

    pub fn select_newest_area(&mut self) {
        let found = self.recent.newest(self.bounds);
        self.show_recalled(found);
    }

    pub fn press(&mut self, at: Point, modifiers: Modifiers) -> Reaction {
        self.pointer = Some(at);
        self.hide_tip();
        self.show_finding(None);
        self.forget_the_press_in_vain();

        if let Some(reaction) = self.press_on_the_notice(at) {
            return reaction;
        }

        if let Some(reaction) = self.press_on_form(at) {
            return reaction;
        }

        if self.press_on_colors(at) || self.press_on_backdrops(at) || self.press_on_the_join_panel(at) {
            return Reaction::Continue;
        }

        if let Some(action) = self.code_chip().and_then(|chip| chip.action_at(at)) {
            return Reaction::Finish(action.ending());
        }

        if let Some(reaction) = self.press_on_the_text(at) {
            return reaction;
        }

        if let Some(part) = self.typing_part_at(at) {
            let pixel = self.on_picture(at);
            self.show_notice(None);
            self.change_typing(|typing| typing.hold(part, pixel, modifiers));
            return Reaction::Continue;
        }

        let button = self.button_at(at);
        let waits_for_a_drag = self.waits_for_a_drag(modifiers);

        if !button.is_some_and(Button::keeps_typing) {
            self.finish_editing();
        }

        if button != Some(Button::Close) {
            self.show_notice(None);
        }

        if let Some(button) = button {
            return self.push(button);
        }

        if self.is_off_the_picture(at) {
            return Reaction::Continue;
        }

        if self.is_cutting() {
            self.press_to_cut(at);
            return Reaction::Continue;
        }

        if self.is_joining() {
            self.press_on_a_capture(at);
            return Reaction::Continue;
        }

        if let Some(measures) = self.measures.take().filter(|_| self.chosen_area().is_some()) {
            self.keep(Box::new(measures));
            return Reaction::Continue;
        }

        let pixel = self.on_picture(at);

        match (self.tool, self.chosen_area()) {
            (Some(Tool::Select), Some(area)) => self.press_to_select(area, pixel, modifiers),
            (Some(tool), Some(area)) => {
                if self.lands_on_nothing(area, pixel, modifiers) {
                    self.waiting_for_a_drag = waits_for_a_drag.then_some(pixel);
                    self.place(tool, pixel);
                }
            }
            (None, Some(_)) => self.press_without_tool(pixel, modifiers),
            _ => self.begin_drag(pixel),
        }

        Reaction::Continue
    }

    pub fn double_press(&mut self, at: Point, modifiers: Modifiers) -> Reaction {
        if self.measures.is_some() || self.is_reading() && !self.is_on_the_text(at) {
            return Reaction::Continue;
        }

        if self.is_for_a_panel(at) || self.is_rearranging() {
            return self.press(at, modifiers);
        }

        if self.typing_part_at(at) == Some(TextPart::Words) {
            let pixel = self.on_picture(at);
            self.change_typing(|typing| typing.mark_the_word(pixel));
            return Reaction::Continue;
        }

        let reaction = self.press(at, modifiers);
        let layer = self.shape_at(self.on_picture(at), modifiers).filter(|_| !self.is_off_the_picture(at));

        if let Some((layer, text)) = layer.and_then(|layer| layer.editable_text().map(|text| (layer, text))) {
            self.reopen(layer, text);
            let pixel = self.on_picture(at);
            self.change_typing(|typing| typing.go_near(pixel, Modifiers::default()));
        }

        reaction
    }

    pub fn triple_press(&mut self, at: Point, modifiers: Modifiers) -> Reaction {
        if self.is_for_a_panel(at) || self.typing_part_at(at) != Some(TextPart::Words) {
            return self.press(at, modifiers);
        }

        self.change_typing(TextEditing::mark_everything);

        Reaction::Continue
    }

    pub fn move_to(&mut self, at: Point, modifiers: Modifiers) {
        let guide_before = self.guide_areas();
        self.pointer = Some(at);
        self.follow_the_monitor();
        self.hover(at, modifiers);

        if self.pull_color(at) || self.pull_backdrop(at) || self.pull_the_gap(at) {
            return;
        }

        if self.pull_the_strip(at) || self.carry_to(at) {
            return;
        }

        let pixel = self.on_picture(at);

        if self.typing.held().is_some() {
            self.pull_typing(pixel);
            return;
        }

        let dragged_area = DRAGGED_AREAS[usize::from(modifiers.is_shift)];

        self.tell_of_a_drag_in_vain(pixel);

        if let Some(drag) = self.drag {
            let pulled_area = PULLED_AREAS[usize::from(modifiers.is_control && !modifiers.is_shift)];
            let area = match self.size_form.ratio().sides() {
                Some(sides) => drag.in_ratio(sides, pixel, self.bounds),
                None => pulled_area(self, drag, dragged_area(drag, pixel, self.bounds)),
            };
            self.select(Some(area));
            return;
        }

        let stretched = self.gathering.stretch_to(pixel);
        self.extend_outlines(stretched);
        self.drag_gathered(pixel);
        self.drag_picked(pixel, dragged_area, modifiers.is_shift);
        let stroke_move = STROKE_MOVES[usize::from(modifiers.is_shift)];
        let pixel = self.kept_on_paper(pixel);
        let changed = self.stroke.as_mut().map(|stroke| stroke_move(stroke.as_mut(), pixel));
        self.show_once_dragged(pixel);
        self.is_straightening = modifiers.is_shift;
        self.dirty.extend(changed);
        self.dirty_on_window.extend(guide_before.into_iter().chain(self.guide_areas()));
        self.refresh_pull();
    }

    pub fn record_when_picked(&mut self) {
        self.records_when_picked = true;
    }

    pub fn record_now_or_when_picked(&mut self) -> Reaction {
        self.records_when_picked = self.toolbar().is_enabled(Button::Record);

        self.push(Button::Record)
    }

    pub fn release(&mut self) -> Reaction {
        let had_a_hold = [
            self.color_panel.let_go(),
            self.backdrop_panel.let_go(),
            self.cutting.let_go(),
            self.join_panel.let_go(),
            self.drop_the_capture(),
        ];

        if had_a_hold.contains(&true) || self.typing.let_go() {
            return Reaction::Continue;
        }

        let Some(drag) = self.drag.take() else {
            self.drop_what_is_held();
            return Reaction::Continue;
        };

        self.settle_selection(drag);
        self.keep_area();

        match self.records_when_picked {
            true => self.push(Button::Record),
            false => Reaction::Continue,
        }
    }

    fn drop_what_is_held(&mut self) {
        if let Some(area) = self.gathering.close_marquee() {
            self.extend_outlines(vec![area]);
            let is_a_click = area.width() <= CLICK_SLOP && area.height() <= CLICK_SLOP;
            self.gather(touched_by(area, self.layers.shapes()).into_iter().filter(|_| !is_a_click).collect());
            return;
        }

        if let Some(pairs) = self.gathering.drop() {
            self.layers.replace_all(pairs);
            self.extend_outlines(self.gathering.each());
            self.forget_hover();
            self.refresh_toolbar();
            return;
        }

        if let Some((original, moved)) = self.picking.drop() {
            self.layers.replace(&original, moved);
            self.refresh_toolbar();
            return;
        }

        self.dirty_on_window.extend(self.guide_areas());

        let is_a_click = self.waiting_for_a_drag.take().is_some();

        let Some(stroke) = self.stroke.take() else {
            return;
        };

        match spot_clicked(&self.to_hide(), stroke.bounds(), CLICK_SLOP) {
            Some(spot) => self.hide(spot),
            None if is_a_click => {}
            None => self.keep(stroke),
        }
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers) -> Reaction {
        self.hide_panel_tip();
        self.show_finding(None);

        if self.carry.is_some() && key != Key::Escape {
            return Reaction::Continue;
        }

        if self.form_panel().is_some() {
            return self.key_on_form(key);
        }

        if self.key_on_colors(key) || self.key_on_backdrops(key) {
            return Reaction::Continue;
        }

        if key != Key::Escape {
            self.show_notice(None);
        }

        if let Some(reaction) = self.key_while_reading(key, modifiers) {
            return reaction;
        }

        if let Some(reaction) = self.key_while_editing(key, modifiers) {
            return reaction;
        }

        if self.key_on_the_strip(key) {
            return Reaction::Continue;
        }

        if let Some(step) = key.arrow_step() {
            self.step(step, modifiers);
            return Reaction::Continue;
        }

        if self.tool == Some(Tool::Select)
            && let Some(reaction) = self.key_while_selecting(key, modifiers)
        {
            return reaction;
        }

        match (key, modifiers.is_control, modifiers.is_shift) {
            (Key::Escape, _, _) => self.escape(),
            (Key::Delete, _, _) => self.delete_picked(),
            (Key::Enter, _, _) => self.push([Button::Copy, Button::Pin][usize::from(self.is_on_a_pin)]),
            (Key::C, true, false) => self.push(Button::Copy),
            (Key::C, true, true) => self.push(Button::CopyText),
            (Key::S, true, _) => self.push(Button::Save),
            (Key::Z, true, false) => self.undo(),
            (Key::Z, true, true) | (Key::Y, true, _) => self.redo(),
            (Key::U, false, false) => self.recall_older_area(),
            (Key::U, false, true) => self.recall_newer_area(),
            (Key::C, false, false) if self.loupe().is_some() => Reaction::Finish(Ending::CopyColor),
            (Key::F, false, false) => self.push(Button::Pin),
            (Key::G, false, false) => self.push(Button::Record),
            (Key::D, false, false) => self.push(Button::Backdrop),
            (Key::D, true, false) if self.is_in_an_editor() => self.duplicate_chosen(),
            (Key::J, false, false) => self.push(Button::Join),
            (_, false, false) => self.choose_tool_by_key(key),
            _ => Reaction::Continue,
        }
    }

    fn escape(&mut self) -> Reaction {
        if self.is_moving_drawings() {
            return Reaction::Continue;
        }

        if self.let_go() || self.close_the_side_panel() {
            return Reaction::Continue;
        }

        self.close()
    }

    pub fn step_back(&mut self) -> Reaction {
        if self.drag.is_some() || self.stroke.is_some() || self.is_moving_drawings() {
            return Reaction::Continue;
        }

        if self.form_panel().is_some() {
            return self.key_on_form(Key::Escape);
        }

        if self.key_on_colors(Key::Escape) || self.key_on_backdrops(Key::Escape) {
            return Reaction::Continue;
        }

        if self.let_go() || self.close_the_side_panel() {
            self.show_notice(None);
            return Reaction::Continue;
        }

        if self.chosen_area().is_none() {
            return self.close();
        }

        self.show_notice(None);
        self.text.stop();
        self.select(None);
        self.keep_area();

        Reaction::Continue
    }

    fn is_moving_drawings(&self) -> bool {
        self.picking.is_editing() || self.gathering.is_moving()
    }

    fn close_the_side_panel(&mut self) -> bool {
        self.close_backdrops() || self.close_joining()
    }

    fn let_go(&mut self) -> bool {
        if self.carry.take().is_some() {
            return true;
        }

        if self.typing.is_typing() {
            self.finish_editing();
            return true;
        }

        if self.picking.picked().is_some() || !self.gathering.is_empty() {
            self.clear_picking();
            return true;
        }

        if self.cutting.unmark() {
            return true;
        }

        let had_tool = self.tool.is_some();
        self.put_tool_down();

        had_tool
    }

    pub fn type_unit(&mut self, unit: u16) {
        if self.form_panel().is_some() && self.size_form.type_unit(unit) {
            self.refresh_form();
            return;
        }

        if self.is_writing_a_color() {
            self.mix_with(|colors| colors.type_unit(unit));
            return;
        }

        self.change_typing(|typing| typing.write(|writing| writing.type_unit(unit)));
    }

    pub fn takes_a_paste(&self) -> bool {
        self.is_writing_a_color() || self.typing.is_typing()
    }

    pub fn paste(&mut self, text: &str) {
        if self.is_writing_a_color() {
            self.mix_with(|colors| colors.paste(text));
            return;
        }

        self.change_typing(|typing| typing.write(|writing| writing.paste(text)));
    }

    pub fn marked_words(&self) -> Option<&str> {
        let words = self.typing.writing().filter(|_| !self.is_writing_a_color())?.marked_words();

        Some(words).filter(|words| !words.is_empty())
    }

    pub fn caret_beat(&self) -> Option<u32> {
        self.typing.beat()
    }

    pub fn blink_caret(&mut self) {
        let before = self.typing_chrome();
        self.typing.blink();
        let looks = [before, self.typing_chrome()].into_iter().flatten();
        self.dirty_on_window.extend(looks.filter_map(|look| look.caret));
    }

    pub fn is_writing_a_color(&self) -> bool {
        self.backdrop_panel.is_writing() || self.color_area().is_some() && self.color_panel.is_writing()
    }

    pub fn take_wanted_pixel(&mut self) -> Option<Point> {
        self.wanted_pixel.take()
    }

    pub fn receive_pixel(&mut self, color: Color) {
        self.mix_with(|colors| {
            colors.take(color);

            Some(color)
        });
    }

    pub fn takes_confirmation(&mut self) -> bool {
        self.size_form.takes_confirmation()
    }

    pub fn end_confirmation(&mut self) {
        self.refresh_form();

        if self.size_form.end_confirmation() {
            self.refresh_form();
        }
    }

    pub fn wheel(&mut self, steps: i32) {
        if let Some((dial, backdrop)) = self.hovered_dial() {
            self.change_backdrop(Some(backdrop.stepped(dial, steps)));
            return;
        }

        if self.wheel_on_the_gap(steps) || self.wheel_on_the_text(steps) {
            return;
        }

        if !self.gathering.is_empty() {
            self.thicken_gathered(steps);
            return;
        }

        if self.picking.picked().is_some() {
            self.thicken_picked(steps);
            return;
        }

        if !self.typing.is_typing() {
            self.climb(steps);
            return;
        }

        let thickness = wheeled_thickness(self.style().thickness, steps);
        self.restyle(StyleChange { thickness: Some(thickness), ..StyleChange::default() });
        self.refresh_toolbar();

        let sizes = self.thickening(steps).text;
        self.edit_text(|text| {
            text.set_font(Font {
                height: sizes.stepped(text.font().height, steps),
                ..text.font()
            })
        });
    }

    pub fn show_tip(&mut self) {
        self.bar_hover.show_tip(self.notices.notice().is_none());
        self.is_panel_tip_shown = self.notices.notice().is_none() && self.hovered_panel_button().is_some();
        self.is_crop_tip_shown = self.notices.notice().is_none() && self.hovered_grip().is_some();
        self.refresh_tip();
    }

    pub fn take_dirty(&mut self) -> Vec<Rect> {
        self.refresh_privacy();
        self.refresh_codes();
        self.refresh_text();
        self.refresh_measures();
        self.refresh_loupe();
        self.refresh_veil();
        self.refresh_paper();
        self.refresh_colors();
        self.refresh_backdrops();
        self.refresh_cuts();
        self.refresh_joins();
        self.refresh_lenses();
        self.refresh_hint();
        let on_window = std::mem::take(&mut self.dirty_on_window);
        let on_picture = std::mem::take(&mut self.dirty);

        on_picture.into_iter().map(|area| self.shown(area)).chain(on_window).collect()
    }

    pub fn loupe(&self) -> Option<Loupe> {
        let is_sizing = self.drag.map_or(self.chosen_area().is_none(), Drag::is_sizing);
        let is_measuring = self.measures.is_some();
        let is_wanted = |at: &Point| self.is_picking_at(*at) || self.shows_loupe && is_sizing && !is_measuring;
        let at = self.pointer.filter(is_wanted)?;
        let pixel = Some(self.on_picture(at)).filter(|pixel| self.bounds.contains(*pixel))?;

        Some(loupe_at(at, self.scale, self.stage(), self.chrome_measure.as_ref()).showing(pixel))
    }

    pub fn exported_area(&self, ending: Ending) -> Option<Rect> {
        match ending {
            Ending::CopyColor => self.loupe().map(|loupe| Rect::sized(loupe.pixel, ONE_PIXEL)),
            Ending::Cancel | Ending::CopyCode | Ending::OpenLink => None,
            Ending::CopyText => self.card(),
            Ending::Copy | Ending::Save | Ending::Pin | Ending::Scroll | Ending::Record => self.taken_area(),
        }
    }

    pub fn cursor_at(&self, at: Point, modifiers: Modifiers) -> Cursor {
        if self.is_on_the_notice(at) {
            return Cursor::Arrow;
        }

        if let Some(drag) = self.drag {
            return drag.cursor();
        }

        if let Some(cursor) = self.picking.cursor().or(self.typing.held().map(TextPart::cursor)) {
            return cursor;
        }

        if self.gathering.is_moving() {
            return Cursor::Move;
        }

        if self.stroke.is_some() {
            return Cursor::Crosshair;
        }

        if let Some(cursor) = self.cursor_on_colors(at).or_else(|| self.cursor_on_backdrops(at)) {
            return cursor;
        }

        if let Some(cursor) = self.cursor_on_cuts(at).or_else(|| self.cursor_on_joins(at)) {
            return cursor;
        }

        let is_on_the_form = self.form_panel().is_some_and(|panel| panel.contains(at));

        if self.button_at(at).is_some() || is_on_the_form || self.is_on_the_chip(at) || self.is_on_the_text(at) {
            return Cursor::Arrow;
        }

        if let Some(part) = self.typing_part_at(at) {
            return part.cursor();
        }

        let pixel = self.on_picture(at);

        if let Some(grab) = self.grab_at(pixel, modifiers) {
            return grab.cursor();
        }

        if self.is_on_the_group(pixel) {
            return Cursor::Move;
        }

        if self.shape_at(pixel, modifiers).is_some() {
            return Cursor::Move;
        }

        let is_on_stage = self.viewport.stage().contains(at);
        let under = [CaptureSession::handle_under, CaptureSession::place_under][usize::from(self.tool.is_some())];
        let handle = self.chosen_area().filter(|_| is_on_stage).and_then(|area| under(self, area, pixel));

        match (self.tool, handle) {
            (None, _) if self.is_area_locked => Cursor::Arrow,
            (None, None) => Cursor::Crosshair,
            (None, Some(handle)) => handle.cursor(),
            (Some(_), None) => Cursor::Arrow,
            (Some(Tool::Text), Some(Handle::BODY)) => Cursor::TextBeam,
            (Some(Tool::Select), Some(Handle::BODY)) => Cursor::Arrow,
            (Some(_), Some(Handle::BODY)) => Cursor::Crosshair,
            (Some(_), Some(handle)) => handle.cursor(),
        }
    }

    pub fn selection(&self) -> Option<Rect> {
        self.chosen_area()
    }

    pub fn veiled(&self, area: Rect) -> Vec<Rect> {
        unlit(area, self.shapes())
    }

    pub fn shapes(&self) -> impl Iterator<Item = &(dyn Shape + 'static)> {
        let is_away = |layer: &Layer| self.carry.as_ref().is_some_and(|carry| carry.holds(layer));
        let at_rest = self.layers.shapes().iter().filter(move |layer| !is_away(layer));
        let shown = at_rest.filter(|layer| !self.typing.is_reopened(layer));
        let kept = shown.map(|layer| self.picking.shown(self.gathering.shown(layer)));
        let editing = self.typing.text().into_iter().map(|text| text as &(dyn Shape + 'static));

        kept.chain(self.shown_stroke()).chain(editing)
    }

    fn shown_stroke(&self) -> Option<&(dyn Shape + 'static)> {
        self.stroke.as_deref().filter(|_| self.waiting_for_a_drag.is_none())
    }

    pub fn marks(&self) -> Vec<Mark> {
        let row_of = |bounds: Rect| bounds.top.clamp(self.bounds.top, self.bounds.bottom);

        self.shapes().map(|shape| Mark { row: row_of(shape.bounds()), color: shape.color() }).collect()
    }

    pub fn chrome(&self) -> Option<Chrome> {
        if let Some(window) = self.lit_window() {
            return Some(self.window_chrome(window));
        }

        let area = self.chosen_area()?;

        Some(Chrome {
            look: self.bar.look(),
            outlined: self.outlined(area),
            grips: self.grips(area),
            label: self.labeled(area).map(|area| self.area_label(area)),
            size_badge: self.labeled(area).and_then(|area| self.size_badge(area)),
            size_form: self.form_panel().map(|panel| self.form_look().chrome(panel, &self.size_form)),
            toolbar: (!self.is_reading()).then(|| self.toolbar().chrome(&self.place_of(area))),
            color_panel: self.color_chrome(),
            tip: self.tip(area).or_else(|| self.pull_hint()),
            picked_outline: self.picked_frame().map(|frame| self.shown(frame)),
            gathered_frame: self.gathered_frame().map(|frame| self.shown(frame)),
            picked_handles: self.picked_handles(),
            pull_handle: self.pull_handle(),
            hovered_outline: self.picking.hovered_bounds().map(|bounds| self.shown(self.outline(bounds))),
            typing: self.typing_chrome(),
            window_outline: self.hovered_window.map(|window| self.shown(window)),
            measured_outline: self.measured_element(),
            found_outlines: self.private_outlines().into_iter().chain(self.code_outlines()).collect(),
            code_chip: self.code_chip(),
            gathered_outlines: self
                .gathering
                .each_at_rest()
                .into_iter()
                .map(|bounds| self.shown(self.outline(bounds)))
                .collect(),
            marquee: self.gathering.marquee().map(|area| self.shown(area)),
            guide: self.guide(),
            cut: self.cut_chrome(),
        })
    }

    fn guide(&self) -> Option<Guide> {
        let stroke = self.shown_stroke().filter(|_| self.is_straightening)?;
        let span = stroke.guide().filter(|span| span.has_length())?;
        let pointer = self.pointer?;
        let offset = self.scale.px(GUIDE_LABEL_OFFSET);
        let text = format!("{}°", span.degrees());
        let origin = pointer.translated(Point { x: offset, y: offset });
        let area = Rect::sized(origin, self.label_size(&text)).moved_inside(self.stage());

        Some(Guide {
            from: self.viewport.point_on_window(span.from),
            to: self.viewport.point_on_window(span.stretched(self.picture_px(GUIDE_RUN)).to),
            label: Label { text, area, text_height: self.scale.px(LABEL_TEXT_HEIGHT) },
        })
    }

    fn guide_areas(&self) -> Vec<Rect> {
        let reach = self.scale.px(GUIDE_REACH);

        self.guide().map(|guide| guide.areas(reach)).into_iter().flatten().collect()
    }

    fn outlined(&self, area: Rect) -> Option<Rect> {
        if self.draws_around() || self.is_rearranging() && area == self.bounds {
            return None;
        }

        let taken = self.taken_area().unwrap_or(area);
        let on_stage = self.shown(taken).intersection(self.viewport.stage()).unwrap_or_default();
        let inside = on_stage.deflated(FIXED_LINE);

        Some(self.grips(area).unwrap_or(inside))
    }

    fn grips(&self, area: Rect) -> Option<Rect> {
        let is_held_still = self.is_area_locked || self.is_rearranging();

        self.selecting.handles(area).filter(|_| !is_held_still).map(|area| self.shown(area))
    }

    fn labeled(&self, area: Rect) -> Option<Rect> {
        let is_told_elsewhere = self.is_whole_size_told && area == self.bounds;

        self.selecting.handles(area).filter(|area| !is_told_elsewhere && !self.covers_the_label_of(*area))
    }

    fn window_chrome(&self, window: Rect) -> Chrome {
        Chrome {
            look: self.bar.look(),
            outlined: None,
            grips: None,
            label: self.measures.is_none().then(|| self.label(window)),
            size_badge: None,
            size_form: None,
            toolbar: None,
            color_panel: None,
            tip: None,
            picked_outline: None,
            picked_handles: Vec::new(),
            pull_handle: None,
            hovered_outline: None,
            typing: None,
            window_outline: self.measures.is_none().then_some(self.shown(window)),
            measured_outline: self.measured_element(),
            found_outlines: Vec::new(),
            code_chip: None,
            gathered_frame: None,
            gathered_outlines: Vec::new(),
            marquee: None,
            guide: None,
            cut: None,
        }
    }

    fn waits_for_a_drag(&self, modifiers: Modifiers) -> bool {
        let has_something_in_hand = self.typing.is_typing() || !self.chosen_shapes().is_empty();
        let careful = self.tool.filter(|tool| self.lets_go_first.contains(tool));

        careful.is_some_and(|tool| waits_for_a_drag(tool, has_something_in_hand, modifiers))
    }

    fn lands_on_nothing(&mut self, area: Rect, at: Point, modifiers: Modifiers) -> bool {
        if self.grabs_shape(at, modifiers) {
            return false;
        }

        let Some(handle) = self.place_under(area, at) else {
            return false;
        };

        if handle != Handle::BODY {
            self.begin_drag(at);
            return false;
        }

        self.clear_picking();

        true
    }

    fn place(&mut self, tool: Tool, at: Point) {
        match tool {
            Tool::Text if self.waiting_for_a_drag.is_none() => self.start_text(at),
            Tool::Stroke(stroke) => self.start_stroke(stroke, at),
            Tool::Badge => self.start_badge(at),
            Tool::Text | Tool::Measure | Tool::Select | Tool::Strip => {}
        }
    }

    fn press_to_select(&mut self, area: Rect, at: Point, modifiers: Modifiers) {
        if let Some(shape) = self.shape_at(at, modifiers).filter(|_| modifiers.is_shift) {
            self.gather(toggled(&self.chosen_shapes(), shape));
            return;
        }

        if !modifiers.is_shift && self.is_on_the_group(at) {
            self.gathering.grab(at);
            return;
        }

        if self.grabs_shape(at, modifiers) {
            self.gathering.clear();
            return;
        }

        let Some(handle) = self.place_under(area, at) else {
            return;
        };

        self.clear_picking();

        if handle != Handle::BODY {
            self.begin_drag(at);
            return;
        }

        self.gathering.start_marquee(at);
    }

    fn key_while_selecting(&mut self, key: Key, modifiers: Modifiers) -> Option<Reaction> {
        match (key, modifiers.is_control, modifiers.is_shift) {
            (Key::A, true, false) => Some(self.gather_all()),
            (Key::D, true, false) => Some(self.duplicate_chosen()),
            (Key::CloseBracket, true, false) => Some(self.reorder_chosen(Layers::bring_to_front, CHOSEN_IN_FRONT)),
            (Key::OpenBracket, true, false) => Some(self.reorder_chosen(Layers::send_to_back, CHOSEN_BEHIND)),
            (Key::Tab, false, is_shift) => Some(self.pick_beside(TAB_STEPS[usize::from(is_shift)])),
            _ => None,
        }
    }

    fn duplicate_chosen(&mut self) -> Reaction {
        let offset = self.picture_px(DUPLICATE_OFFSET);
        let shift = Point { x: offset, y: offset };
        let text_measure = Rc::clone(&self.text_measure);
        let shifted = |layer: &Layer| refit(layer, layer.bounds().translated(shift), text_measure.as_ref());
        let copies: Vec<Layer> = self.layers.in_order(&self.chosen_shapes()).iter().map(shifted).collect();

        if copies.is_empty() {
            return Reaction::Continue;
        }

        let count = copies.len();
        let added = self.layers.add_all(copies);
        self.dirty.extend(added);
        let shapes = self.layers.shapes();
        self.gather(shapes[shapes.len() - count..].to_vec());

        Reaction::Continue
    }

    fn reorder_chosen(&mut self, reorder: fn(&mut Layers, &[Layer]) -> Vec<Rect>, place: ChosenPlace) -> Reaction {
        let chosen = self.chosen_shapes();

        if chosen.is_empty() {
            return Reaction::Continue;
        }

        let changed = reorder(&mut self.layers, &chosen);
        self.dirty.extend(changed.into_iter().chain(chosen.iter().map(|layer| layer.bounds())));
        let shapes = self.layers.shapes();
        let start = place(shapes.len(), chosen.len());
        self.gather(shapes[start..start + chosen.len()].to_vec());

        Reaction::Continue
    }

    fn pick_beside(&mut self, step: isize) -> Reaction {
        let shapes = self.layers.shapes();
        let count = shapes.len() as isize;

        if count == 0 {
            return Reaction::Continue;
        }

        let picked = self.picking.picked().and_then(|picked| shapes.iter().position(|layer| Rc::ptr_eq(layer, picked)));
        let from = picked.map_or([-1, count][usize::from(step < 0)], |index| index as isize);
        let next = Rc::clone(&shapes[(from + step).rem_euclid(count) as usize]);
        self.gather(vec![next]);

        Reaction::Continue
    }

    fn gather_all(&mut self) -> Reaction {
        self.gather(self.layers.shapes().to_vec());

        Reaction::Continue
    }

    fn gather(&mut self, layers: Vec<Layer>) {
        self.clear_picking();

        if let [only] = layers.as_slice() {
            let changed = self.picking.pick(Rc::clone(only));
            self.extend_outlines(changed);
            self.refresh_toolbar();
            return;
        }

        let changed = self.gathering.gather(layers);
        self.extend_outlines(changed);
        self.refresh_toolbar();
    }

    fn chosen_shapes(&self) -> Vec<Layer> {
        let picked = self.picking.picked().cloned();

        picked.into_iter().chain(self.gathering.group().iter().cloned()).collect()
    }

    fn is_on_the_group(&self, at: Point) -> bool {
        self.gathered_frame().is_some_and(|frame| frame.contains(at))
    }

    fn gathered_frame(&self) -> Option<Rect> {
        self.gathering.bounds().map(|bounds| self.outline(bounds))
    }

    fn drag_gathered(&mut self, at: Point) {
        let (Some(grab), Some(start)) = (self.gathering.grabbed_at(), self.gathering.start()) else {
            return;
        };

        let moved = Drag::Move { grab, start }.selection(at, self.room_to_draw());
        let offset = shift_between(start, moved);
        let text_measure = Rc::clone(&self.text_measure);
        let shifted = |layer: &Layer| refit(layer, layer.bounds().translated(offset), text_measure.as_ref());
        let previews = self.gathering.group().iter().map(shifted).collect();
        let changed = self.gathering.show_moved(previews);
        self.extend_outlines(changed);
    }

    fn nudge_gathered(&mut self, by: Point) {
        let Some(bounds) = self.gathering.bounds() else {
            return;
        };

        let offset = shift_between(bounds, bounds.nudged(by, self.room_to_draw()));
        let text_measure = Rc::clone(&self.text_measure);
        self.change_gathered(|layer| refit(layer, layer.bounds().translated(offset), text_measure.as_ref()));
    }

    fn thicken_gathered(&mut self, steps: i32) {
        let (by, text_measure) = (self.thickening(steps), Rc::clone(&self.text_measure));
        let measure = |text: &str, height: i32| text_measure.measure(text, height);
        self.change_gathered(|layer| Rc::from(layer.thickened(by, &measure)));
        self.refresh_toolbar();
    }

    fn change_gathered(&mut self, change: impl Fn(&Layer) -> Layer) {
        self.alter_gathered(change, Layers::replace_all);
    }

    fn alter_gathered(&mut self, change: impl Fn(&Layer) -> Layer, keep: fn(&mut Layers, Vec<(Layer, Layer)>)) {
        let group = self.gathering.group().to_vec();
        let changed: Vec<Layer> = group.iter().map(|layer| unless_alike(layer, change(layer))).collect();
        let pairs = group.into_iter().zip(changed.iter().cloned());
        let replaced: Vec<(Layer, Layer)> = pairs.filter(|(before, after)| !Rc::ptr_eq(before, after)).collect();

        if replaced.is_empty() || self.gathering.is_moving() {
            return;
        }

        keep(&mut self.layers, replaced);
        let outlines = self.gathering.gather(changed);
        self.extend_outlines(outlines);
        self.forget_hover();
    }

    fn forget_hover(&mut self) {
        let changed = self.picking.hover(None);
        self.extend_outlines(changed);
    }

    fn press_without_tool(&mut self, at: Point, modifiers: Modifiers) {
        if self.grabs_shape(at, modifiers) {
            return;
        }

        self.clear_picking();

        if !self.is_area_locked {
            self.begin_drag(at);
            self.note_a_press_in_vain(at);
        }
    }

    fn grabs_shape(&mut self, at: Point, modifiers: Modifiers) -> bool {
        if let Some(grab) = self.grab_at(at, modifiers) {
            self.picking.grab(grab);
            return true;
        }

        let Some(layer) = self.shape_at(at, modifiers) else {
            return false;
        };

        let start = self.outline(layer.bounds());
        let changed = self.picking.pick(layer);
        self.extend_outlines(changed);
        self.refresh_toolbar();
        self.picking.grab(Grab::Frame(Drag::Move { grab: at, start }));

        true
    }

    fn drag_picked(&mut self, at: Point, dragged_area: DraggedArea, is_straight: bool) {
        let (bounds, gap) = (self.room_to_draw(), self.picture_px(OUTLINE_GAP));
        let room = self.room_in_sight();
        let text_measure = Rc::clone(&self.text_measure);
        let picked_end = PICKED_ENDS[usize::from(is_straight)];
        let picked_pointer = PICKED_POINTERS[usize::from(is_straight)];

        let fit = |layer: &Layer, grab: Grab| match grab {
            Grab::Frame(drag @ Drag::Resize { .. }) => {
                reframe(layer, dragged_area(drag, at, bounds).deflated(gap), text_measure.as_ref())
            }
            Grab::Frame(drag) => {
                let whole = || refit(layer, dragged_area(drag, at, bounds).deflated(gap), text_measure.as_ref());

                drag.grabbed_at().and_then(|grab| pulled_to(layer, (grab, at), room)).unwrap_or_else(whole)
            }
            Grab::End(end) => with_end_at(layer, end, picked_end(layer.as_ref(), end, at).clamped(bounds)),
            Grab::Pointer => with_pointer_at(layer, picked_pointer(layer.as_ref(), at).clamped(bounds)),
        };

        let dragged = self.picking.drag_to(fit);
        self.extend_outlines(dragged);
    }

    fn picked_frame(&self) -> Option<Rect> {
        let layer = self.picking.current().filter(|layer| layer.ends().is_none())?;

        Some(self.outline(layer.frame()))
    }

    fn picked_ends(&self) -> Option<Vec<Point>> {
        self.picking.current()?.ends()
    }

    fn picked_handles(&self) -> Vec<Rect> {
        let size = self.scale.px(HANDLE_SIZE);
        let shown_end = |end| square_around(self.viewport.point_on_window(end), size);
        let ends = self.picked_ends().map(|ends| ends.into_iter().map(shown_end).collect());

        ends.or_else(|| self.picked_frame().map(|frame| handle_squares(self.shown(frame), size))).unwrap_or_default()
    }

    fn picked_grab(&self, at: Point) -> Option<Grab> {
        let reach = self.picture_px(GRIP_REACH);
        let is_near = |point: Point| at.is_near_segment(point, point, reach);

        if let Some(ends) = self.picked_ends() {
            return ends.into_iter().position(is_near).map(Grab::End);
        }

        if self.picked_pointer().is_some_and(is_near) {
            return Some(Grab::Pointer);
        }

        let frame = self.picked_frame()?;
        let corner = handle_points(frame).into_iter().find(|point| is_near(*point));
        let resize = |point: Point| handle_at(frame, point, reach).filter(|handle| *handle != Handle::BODY);

        if let Some(handle) = corner.and_then(resize) {
            return Some(Grab::Frame(Drag::Resize { handle, start: frame }));
        }

        if self.rim_grip(at).is_some() {
            return Some(Grab::Pointer);
        }

        let handle = resize(at)?;

        Some(Grab::Frame(Drag::Resize { handle, start: frame }))
    }

    fn picked_pointer(&self) -> Option<Point> {
        self.picking.current()?.pointer()
    }

    fn rim_grip(&self, at: Point) -> Option<Point> {
        let reach = self.picture_px(GRIP_REACH);
        let frame = self.picked_frame()?;
        let is_on_a_handle = handle_points(frame).into_iter().any(|point| at.is_near_segment(point, point, reach));

        self.picking.current()?.rim_toward(at, reach).filter(|_| !is_on_a_handle)
    }

    fn pull_grip(&self) -> Option<Point> {
        let rim = || self.pointer_on_picture().filter(|_| !self.picking.is_editing()).and_then(|at| self.rim_grip(at));

        self.picked_pointer().or_else(rim)
    }

    fn pull_handle(&self) -> Option<Rect> {
        let grip = self.viewport.point_on_window(self.pull_grip()?);

        Some(square_around(grip, self.scale.px(PULL_HANDLE_SIZE)))
    }

    fn pull_hint(&self) -> Option<Label> {
        let hovered = || self.pointer_on_picture().and_then(|at| self.picked_grab(at));
        let grab = self.picking.grabbed().or_else(hovered);
        let pointer = self.pointer.filter(|_| grab == Some(Grab::Pointer))?;
        let text = [self.texts.pull_pointer, self.texts.drop_pointer][usize::from(self.picked_pointer().is_some())];
        let offset = self.scale.px(GUIDE_LABEL_OFFSET);
        let origin = pointer.translated(Point { x: offset, y: offset });
        let area = Rect::sized(origin, self.label_size(text)).moved_inside(self.stage());

        Some(Label {
            text: text.to_owned(),
            area,
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        })
    }

    fn pull_areas(&self) -> Vec<Rect> {
        let edge = self.scale.px(GRIP_REACH);
        let handle = self.pull_handle().map(|handle| handle.inflated(edge));

        handle.into_iter().chain(self.pull_hint().map(|hint| hint.area)).collect()
    }

    fn refresh_pull(&mut self) {
        let now = self.pull_areas();
        let before = std::mem::replace(&mut self.pull_shown, now.clone());
        self.dirty_on_window.extend(before.into_iter().chain(now));
    }

    fn clear_picking(&mut self) -> Reaction {
        let changed = [self.picking.clear(), self.gathering.clear()].concat();
        self.extend_outlines(changed);
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn delete_picked(&mut self) -> Reaction {
        let doomed = self.chosen_shapes();

        if doomed.is_empty() {
            return Reaction::Continue;
        }

        self.clear_picking();
        let renumbered = self.layers.remove_all(&doomed);
        self.dirty.extend(renumbered);
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn shape_at(&self, at: Point, modifiers: Modifiers) -> Option<Layer> {
        self.layer_at(at).filter(|_| modifiers.reaches_shapes() && !self.is_rearranging() && !self.is_reading())
    }

    fn grab_at(&self, at: Point, modifiers: Modifiers) -> Option<Grab> {
        self.picked_grab(at).filter(|_| modifiers.reaches_shapes())
    }

    fn layer_at(&self, at: Point) -> Option<Layer> {
        let area = self.chosen_area()?;
        let is_inside = self.place_under(area, at) == Some(Handle::BODY);

        is_inside.then(|| self.layers.at(at, self.picture_px(HIT_SLOP))).flatten()
    }

    fn extend_outlines(&mut self, bounds: Vec<Rect>) {
        let handle_reach = self.picture_px(HANDLE_SIZE);
        let outlines: Vec<Rect> =
            bounds.into_iter().map(|bounds| self.outline(bounds).inflated(handle_reach)).collect();
        self.dirty.extend(outlines);
    }

    fn outline(&self, bounds: Rect) -> Rect {
        bounds.inflated(self.picture_px(OUTLINE_GAP))
    }

    fn handle_under(&self, area: Rect, at: Point) -> Option<Handle> {
        if self.is_area_locked {
            return area.contains(at).then_some(Handle::BODY);
        }

        self.selecting.handle_at(area, at, self.picture_px(GRIP_REACH))
    }

    fn place_under(&self, area: Rect, at: Point) -> Option<Handle> {
        self.handle_under(area, at).or_else(|| self.draws_around().then_some(Handle::BODY))
    }

    fn draws_around(&self) -> bool {
        (self.has_paper || self.layers.backdrop().is_some()) && self.chosen_area() == Some(self.bounds)
    }

    fn room_to_draw(&self) -> Rect {
        if self.layers.backdrop().is_some() {
            return self.paper();
        }

        if !self.draws_around() {
            return self.bounds;
        }

        self.viewport.area_on_picture(self.viewport.stage()).union(self.paper())
    }

    fn kept_on_paper(&self, at: Point) -> Point {
        if !self.draws_around() && self.layers.backdrop().is_none() {
            return at;
        }

        at.clamped(self.room_to_draw())
    }

    fn paper(&self) -> Rect {
        if let Some((backdrop, card)) = self.layers.backdrop().zip(self.chosen_area()) {
            return backdrop.canvas(card).union(self.bounds);
        }

        if !self.draws_around() {
            return self.bounds;
        }

        paper_around(self.bounds, self.shapes(), self.scale)
    }

    fn taken_area(&self) -> Option<Rect> {
        let card = self.card()?;

        Some(self.layers.backdrop().map_or(card, |backdrop| backdrop.canvas(card)))
    }

    pub fn card(&self) -> Option<Rect> {
        let area = self.chosen_area()?;
        let is_grown = self.draws_around() && self.layers.backdrop().is_none();

        Some(if is_grown { self.paper() } else { area })
    }

    pub fn backdrop(&self) -> Option<Backdrop> {
        self.layers.backdrop()
    }

    pub fn paint_backdrops_for(&mut self, hue: Option<f32>) {
        self.choices = self.choices.with_backdrop(self.choices.backdrop().on_a_picture_of(hue));
    }

    fn begin_drag(&mut self, at: Point) {
        let drag = self.selecting.drag_from(self.chosen_area(), at, self.picture_px(GRIP_REACH));
        self.drag = drag;

        if matches!(drag, Some(Drag::Draw { .. })) {
            self.select(Some(Rect::spanning(at, at)));
        }
    }

    fn start_stroke(&mut self, stroke: Stroke, at: Point) {
        let drawn = self.staged(stroke.start(at, self.ink()), self.style());

        self.begin_shape(drawn);
    }

    fn staged(&self, shape: Box<dyn Shape>, style: Style) -> Box<dyn Shape> {
        let styled = shape.with_extras(style.extras).unwrap_or(shape);
        let stage = Stage {
            room: self.room_in_sight(),
            scale: self.scale,
            zoom: drawing_sizes::zoom(style),
        };

        styled.staged(stage).unwrap_or(styled)
    }

    fn room_in_sight(&self) -> Rect {
        let area = self.chosen_area().unwrap_or(self.bounds);

        self.viewport.area_on_picture(self.viewport.stage()).intersection(area).unwrap_or(area)
    }

    fn start_badge(&mut self, at: Point) {
        let style = self.style();
        let diameter = badge_diameter(style, self.scale);
        self.begin_shape(Box::new(Badge::new(at, self.layers.next_number(), style.color, diameter)));
    }

    fn begin_shape(&mut self, shape: Box<dyn Shape>) {
        self.dirty.push(shape.bounds());
        self.stroke = Some(shape);
    }

    fn show_once_dragged(&mut self, to: Point) {
        let slop = self.picture_px(CLICK_SLOP);

        if self.waiting_for_a_drag.is_some_and(|from| to.is_dragged_from(from, slop)) {
            self.waiting_for_a_drag = None;
            self.dirty.extend(self.stroke.as_deref().map(|stroke| stroke.bounds()));
        }
    }

    fn start_text(&mut self, at: Point) {
        let text = Text::new(at, self.font()).on(self.style().backing);
        self.typing.start(text, self.room_for_text(at));
        self.change_typing(|_| {});
    }

    fn change_typing<T>(&mut self, change: impl FnOnce(&mut TextEditing) -> T) -> Option<T> {
        let before = self.typing.frame()?;
        let steps = [Button::Undo, Button::Redo].map(|button| self.toolbar().is_enabled(button));
        let answer = change(&mut self.typing);
        let after = self.typing.frame().unwrap_or(before);
        self.dirty.push(before.union(after).inflated(self.picture_px(HANDLE_SIZE)));

        if steps != [Button::Undo, Button::Redo].map(|button| self.toolbar().is_enabled(button)) {
            self.refresh_toolbar();
        }

        Some(answer)
    }

    fn edit_text(&mut self, change: impl FnOnce(&mut Text)) {
        self.change_typing(|typing| typing.edit(change));
    }

    fn typing_part_at(&self, at: Point) -> Option<TextPart> {
        let is_free = !self.is_off_the_picture(at) && self.button_at(at).is_none();

        self.typing.part_at(self.on_picture(at), self.picture_px(GRIP_REACH)).filter(|_| is_free)
    }

    fn pull_typing(&mut self, to: Point) {
        let (area, around, margin) = (self.text_area(), self.room_to_draw(), self.scale.px(TEXT_MARGIN));
        self.change_typing(|typing| typing.pull(to, |at| room_beside(at, [area, around]) - margin));
    }

    fn room_for_text(&self, at: Point) -> i32 {
        room_beside(at, [self.text_area(), self.room_to_draw()]) - self.scale.px(TEXT_MARGIN)
    }

    fn text_area(&self) -> Rect {
        self.chosen_area().unwrap_or(self.bounds)
    }

    fn typing_chrome(&self) -> Option<TypingChrome> {
        let look = self.typing.look()?;
        let caret_width = self.scale.px(CARET_WIDTH);
        let grip = self.viewport.point_on_window(look.grip.origin());

        let caret = look.caret.map(|caret| {
            let shown = self.shown(caret);
            let inset = shown.height() / CARET_INSET_SHARE;
            let left = shown.left - caret_width / 2;

            Rect {
                left,
                top: shown.top + inset,
                right: left + caret_width,
                bottom: shown.bottom - inset,
            }
        });

        Some(TypingChrome {
            frame: self.shown(look.frame),
            grip: square_around(grip, self.scale.px(HANDLE_SIZE)),
            caret,
            ..look
        })
    }

    fn finish_editing(&mut self) {
        let Some((text, reopened)) = self.typing.finish() else {
            return;
        };

        self.dirty.push(text.editing_box().inflated(self.picture_px(HANDLE_SIZE)));

        let Some(original) = reopened else {
            self.keep(Box::new(text));
            return;
        };

        self.put_back(&original, text);
    }

    fn reopen(&mut self, layer: Layer, text: Text) {
        self.clear_picking();
        self.dirty.push(layer.bounds());
        let room = self.room_for_text(text.at());
        self.typing.reopen(layer, text, room);
        self.change_typing(|_| {});
    }

    fn put_back(&mut self, original: &Layer, text: Text) {
        self.dirty.push(original.bounds());
        self.refresh_toolbar();

        if !text.is_visible() {
            self.layers.remove(original);
            return;
        }

        let is_unchanged = original.editable_text().is_some_and(|before| before.is_same(&text));

        if is_unchanged {
            return;
        }

        self.layers.replace(original, Rc::new(text));
    }

    fn key_while_editing(&mut self, key: Key, modifiers: Modifiers) -> Option<Reaction> {
        if self.typing.is_typing() && key == Key::Escape {
            self.finish_editing();
            return Some(Reaction::Continue);
        }

        let is_taken = self.change_typing(|typing| typing.press_key(key, modifiers))?;

        (is_taken || !modifiers.is_control).then_some(Reaction::Continue)
    }

    fn undo(&mut self) -> Reaction {
        match self.change_typing(TextEditing::undo) {
            Some(true) => Reaction::Continue,
            _ => self.walk_history(Layers::undo),
        }
    }

    fn redo(&mut self) -> Reaction {
        let redone = self.change_typing(|typing| {
            typing.write(|writing| {
                writing.redo();
            })
        });

        redone.map_or_else(|| self.walk_history(Layers::redo), |_| Reaction::Continue)
    }

    fn keep(&mut self, shape: Box<dyn Shape>) {
        self.dirty.push(shape.bounds());

        if shape.is_visible() {
            self.layers.add(Rc::from(shape));
            self.refresh_toolbar();
        }
    }

    pub fn finish(&mut self, ending: Ending) -> Reaction {
        self.finish_editing();

        match self.chosen_area() {
            Some(_) => Reaction::Finish(ending),
            None => Reaction::Continue,
        }
    }

    fn push(&mut self, button: Button) -> Reaction {
        if !self.toolbar().is_enabled(button) {
            return Reaction::Continue;
        }

        match button {
            Button::Tool(tool) => self.choose_tool(tool),
            Button::Variant(tool) => self.choose_variant(tool),
            Button::Backing(backing) => self.toggle_backing(backing),
            Button::Extra(extra) => self.toggle_extra(extra),
            Button::Color(index) => self.choose_color(index),
            Button::AnyColor => self.toggle_colors(),
            Button::Size(index) | Button::Zoom(index) => self.choose_size(index),
            Button::Round(is_round) => self.choose_glass(is_round),
            Button::FindData => self.find_data(),
            Button::HideData => self.hide_all(),
            Button::Backdrop => self.toggle_backdrops(),
            Button::Join => self.toggle_joining(),
            Button::Seam(seam) => self.choose_seam(seam),
            Button::Duplicate => self.duplicate_chosen(),
            Button::Delete => self.delete_picked(),
            Button::Undo => self.undo(),
            Button::Redo => self.redo(),
            Button::Copy => self.finish(Ending::Copy),
            Button::CopyText => self.read_or_copy_text(),
            Button::Save => self.finish(Ending::Save),
            Button::Pin => self.finish(Ending::Pin),
            Button::Scroll => self.finish(Ending::Scroll),
            Button::Record => self.finish(Ending::Record),
            Button::Close => self.close(),
            Button::ExactSize => self.toggle_size_form(),
            Button::AreaLock(_) => self.toggle_area_lock(),
        }
    }

    fn toggle_area_lock(&mut self) -> Reaction {
        let Some(area) = self.chosen_area() else {
            return Reaction::Continue;
        };

        let reach = self.picture_px(HANDLE_SIZE);
        self.is_area_locked = !self.is_area_locked;
        self.dirty.extend(area.inflated(reach).without(&[area.deflated(reach)]));
        self.refresh_surroundings();

        Reaction::Continue
    }

    fn toggle_size_form(&mut self) -> Reaction {
        let Some(area) = self.chosen_area() else {
            return Reaction::Continue;
        };

        self.refresh_form();

        if !self.size_form.close() {
            self.size_form.open(area.size());
        }

        self.refresh_form();

        Reaction::Continue
    }

    fn press_on_form(&mut self, at: Point) -> Option<Reaction> {
        let panel = self.form_panel()?;

        if self.button_at(at) == Some(Button::ExactSize) {
            return None;
        }

        let part = self.form_look().part_at(panel, at);
        self.refresh_form();

        match part {
            Some(part) => {
                if let Some(size) = self.size_form.press(part) {
                    self.apply_size(size);
                }
            }
            None if panel.contains(at) => {}
            None => {
                self.size_form.close();
            }
        }

        self.refresh_form();

        Some(Reaction::Continue)
    }

    fn key_on_form(&mut self, key: Key) -> Reaction {
        self.refresh_form();

        match key {
            Key::Escape => {
                self.size_form.close();
            }
            Key::Enter => {
                if let Some(size) = self.size_form.wanted() {
                    self.apply_size(size);
                }
            }
            Key::Tab => self.size_form.switch_field(),
            _ => {}
        }

        self.refresh_form();

        Reaction::Continue
    }

    fn apply_size(&mut self, size: Size) {
        let Some(area) = self.chosen_area() else {
            return;
        };

        self.refresh_form();
        self.size_form.confirm();
        self.select(Some(placed(area, size, self.bounds)));
        self.keep_area();
        self.refresh_form();
    }

    fn refresh_form(&mut self) {
        let badge = self.chosen_area().and_then(|area| self.labeled(area)).and_then(|area| self.size_badge(area));
        let panel = self.form_panel().map(|panel| panel.inflated(self.scale.px(FORM_SHADOW)));
        self.dirty_on_window.extend(badge.map(|badge| badge.label.area).into_iter().chain(panel));
    }

    fn offers_exact_size(&self) -> bool {
        !self.is_on_a_pin && !self.has_paper && !self.is_whole_size_told
    }

    fn form_look(&self) -> FormLook<'_> {
        FormLook {
            scale: self.scale,
            measure: self.chrome_measure.as_ref(),
            texts: self.texts,
        }
    }

    fn size_badge(&self, area: Rect) -> Option<SizeBadge> {
        if !self.offers_exact_size() {
            return None;
        }

        let text = self.label_text(area);
        let look = self.form_look();
        let size = look.badge_size(&text, &self.size_form);
        let origin = label_origin(self.in_view(area), size, self.scale.px(LABEL_GAP), self.stage());
        let hovered = self.bar_hover.hovered().and_then(|(button, _)| match button {
            Button::ExactSize => Some(BadgeButton::Chevron),
            Button::AreaLock(_) => Some(BadgeButton::Lock),
            _ => None,
        });

        Some(look.badge(text, origin, &self.size_form, hovered, self.is_area_locked))
    }

    fn form_panel(&self) -> Option<Rect> {
        let badge = self.chosen_area().and_then(|area| self.labeled(area)).and_then(|area| self.size_badge(area))?;

        self.size_form.is_open().then(|| self.form_look().panel(badge.label.area, self.stage()))
    }

    fn area_label(&self, area: Rect) -> Label {
        self.size_badge(area).map_or_else(|| self.label(area), |badge| badge.label)
    }

    fn choose_tool(&mut self, tool: Tool) -> Reaction {
        self.clear_picking();
        self.tool = (self.tool != Some(tool)).then_some(tool);
        self.choices = self.choices.using(tool);
        self.cutting.put_away();
        self.close_joining();
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn choose_variant(&mut self, tool: Tool) -> Reaction {
        if self.picking.picked().is_some() {
            return self.turn_picked_into(tool);
        }

        if self.tool == Some(tool) {
            return Reaction::Continue;
        }

        self.choose_tool(tool)
    }

    fn turn_picked_into(&mut self, tool: Tool) -> Reaction {
        let Tool::Stroke(stroke) = tool else {
            return Reaction::Continue;
        };

        let style = self.choices.style_of(tool);
        let ink = drawing_sizes::ink(style, self.scale);
        let area = self.picking.picked().map(|layer| layer.detail().unwrap_or(layer.bounds()));
        let turned = area.map(|area| Layer::from(redrawn(self.staged(stroke.start(area.origin(), ink), style), area)));
        self.change_picked(|layer| turned.unwrap_or_else(|| Rc::clone(layer)));
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn choose_tool_by_key(&mut self, key: Key) -> Reaction {
        let Some((_, tool)) = TOOL_KEYS.into_iter().find(|(letter, _)| *letter == key) else {
            return Reaction::Continue;
        };

        self.push(Button::Tool(tool))
    }

    fn put_tool_down(&mut self) -> Reaction {
        self.tool = None;
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn choose_size(&mut self, index: usize) -> Reaction {
        let thickness = preset_thickness(self.styled_tool(), index);
        self.restyle(StyleChange { thickness, ..StyleChange::default() });
        self.resize_picked();
        let height = self.font().height;
        self.edit_text(|text| text.set_font(Font { height, ..text.font() }));
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn resize_picked(&mut self) {
        let [up, down] = drawing_sizes::exactly(self.style().thickness, self.scale);
        let text_measure = Rc::clone(&self.text_measure);
        let measure = |text: &str, height: i32| text_measure.measure(text, height);

        let resized = |layer: &Layer| -> Layer { Rc::from(layer.thickened(up, &measure).thickened(down, &measure)) };

        self.change_picked(resized);
        self.change_gathered(resized);
    }

    fn choose_color(&mut self, index: usize) -> Reaction {
        self.layers.end_step();
        PALETTE.get(index).into_iter().for_each(|color| self.color_with(*color));

        Reaction::Continue
    }

    fn color_with(&mut self, color: Color) {
        self.restyle(StyleChange { color: Some(color), ..StyleChange::default() });
        self.recolor_picked();
        self.edit_text(|text| text.set_font(Font { color, ..text.font() }));
        self.refresh_toolbar();
    }

    fn mix_color(&mut self, color: Option<Color>) {
        let Some(color) = color else {
            return;
        };

        self.choices = self.choices.with_own_color(color);
        self.color_with(color);
    }

    fn toggle_colors(&mut self) -> Reaction {
        if self.color_panel.close() {
            return Reaction::Continue;
        }

        let color = self.toolbar().own_color();
        self.layers.end_step();
        self.color_panel.open(color);
        self.mix_color(Some(color));

        Reaction::Continue
    }

    fn press_on_colors(&mut self, at: Point) -> bool {
        let Some(area) = self.color_area() else {
            return false;
        };

        if area.contains(at) {
            let part = self.color_look().part_at(area, at);
            self.color_panel.press(part);
            self.pull_color(at);
            return true;
        }

        if self.is_picking_at(at) {
            self.wanted_pixel = Some(self.on_picture(at));
            return true;
        }

        if self.button_at(at) != Some(Button::AnyColor) {
            self.color_panel.close();
        }

        false
    }

    fn key_on_colors(&mut self, key: Key) -> bool {
        if self.color_area().is_none() {
            return false;
        }

        if key == Key::Escape {
            self.color_panel.step_back();
            return true;
        }

        let is_writing = self.color_panel.is_writing();

        if !is_writing {
            self.color_panel.close();
        }

        is_writing
    }

    fn pull_color(&mut self, at: Point) -> bool {
        let Some((area, part)) = self.color_area().zip(self.color_panel.held()) else {
            return false;
        };

        let share = self.color_look().share_at(area, part, at);
        let color = self.color_panel.pull(share);
        self.mix_color(Some(color));

        true
    }

    fn is_picking_at(&self, at: Point) -> bool {
        let is_beside = self.color_area().is_none_or(|area| !area.contains(at));
        let is_picking = self.color_panel.is_picking() || self.backdrop_panel.is_picking();

        is_picking && is_beside && !self.is_off_the_picture(at)
    }

    fn is_for_a_panel(&self, at: Point) -> bool {
        let panels = [self.color_area(), self.side_area()];

        panels.into_iter().flatten().any(|area| area.contains(at)) || self.is_picking_at(at) || self.is_on_the_text(at)
    }

    fn mix_with(&mut self, change: impl FnOnce(&mut ColorPanel) -> Option<Color>) {
        if self.color_panel.is_open() {
            let color = change(&mut self.color_panel);
            self.mix_color(color);
            return;
        }

        let color = change(self.backdrop_panel.colors());
        let repainted = color.zip(self.layers.backdrop());

        if let Some((color, backdrop)) = repainted {
            self.change_backdrop(Some(self.backdrop_panel.repaint(backdrop, color)));
        }
    }

    fn toggle_backdrops(&mut self) -> Reaction {
        if self.close_backdrops() {
            return Reaction::Continue;
        }

        self.close_joining();
        self.backdrop_panel.open();
        self.layers.end_step();
        self.change_backdrop(Some(self.layers.backdrop().unwrap_or(self.choices.backdrop())));

        Reaction::Continue
    }

    fn close_backdrops(&mut self) -> bool {
        let was_open = self.backdrop_panel.close();
        self.refresh_toolbar();

        was_open
    }

    fn change_backdrop(&mut self, backdrop: Option<Backdrop>) {
        self.choices = backdrop.map_or(self.choices, |backdrop| self.choices.with_backdrop(backdrop));
        self.layers.put_on(backdrop);
        self.backdrop_panel.follow(backdrop);
        self.refresh_toolbar();
    }

    pub fn side_room(&self) -> Size {
        match (self.backdrop_panel.is_open(), self.is_joining()) {
            (true, _) => self.backdrop_look().size(),
            (false, true) => self.join_look().size(),
            (false, false) => Size::default(),
        }
    }

    fn side_area(&self) -> Option<Rect> {
        let (stage, width) = (self.stage(), self.side_room().width);

        (width > 0).then(|| Rect { left: stage.left - width, right: stage.left, ..stage })
    }

    fn backdrop_area(&self) -> Option<Rect> {
        self.side_area().filter(|_| self.backdrop_panel.is_open())
    }

    fn is_rearranging(&self) -> bool {
        self.is_cutting() || self.is_joining()
    }

    fn backdrop_look(&self) -> BackdropLook<'_> {
        BackdropLook {
            colors: self.color_look(),
            card: self.card().unwrap_or(self.bounds).size(),
        }
    }

    fn press_on_backdrops(&mut self, at: Point) -> bool {
        let Some(area) = self.backdrop_area() else {
            return false;
        };

        if self.is_picking_at(at) {
            self.wanted_pixel = Some(self.on_picture(at));
            return true;
        }

        if !area.contains(at) {
            self.backdrop_panel.rest();
            return false;
        }

        self.finish_editing();
        self.show_notice(None);
        self.layers.end_step();
        let shown = self.layers.backdrop();
        let part = self.backdrop_look().part_at(area, shown, at);
        let grip = self.backdrop_look().grip_at(area, shown, at);
        let next = self.backdrop_panel.press(part, shown, self.choices.backdrop());
        self.backdrop_panel.grab(grip);
        self.change_backdrop(next);
        self.pull_backdrop(at);

        true
    }

    fn pull_backdrop(&mut self, at: Point) -> bool {
        let held = self.backdrop_area().zip(self.backdrop_panel.held()).zip(self.layers.backdrop());

        let Some(((area, part), backdrop)) = held else {
            return false;
        };

        let at = Point { x: at.x + self.backdrop_panel.grip(), ..at };
        let share = self.backdrop_look().share_at(area, Some(backdrop), (part, at));
        let pulled = self.backdrop_panel.pull(share, backdrop);
        self.change_backdrop(Some(pulled));

        true
    }

    fn key_on_backdrops(&mut self, key: Key) -> bool {
        let is_writing = self.backdrop_panel.is_writing();
        let is_busy = is_writing || self.backdrop_panel.is_picking();

        if key == Key::Escape && is_busy {
            self.backdrop_panel.rest();
        }

        is_writing || key == Key::Escape && is_busy
    }

    fn cursor_on_backdrops(&self, at: Point) -> Option<Cursor> {
        let held = self.backdrop_panel.held();
        let area = self.backdrop_area().filter(|area| area.contains(at) || held.is_some())?;

        match held.or_else(|| self.backdrop_look().part_at(area, self.layers.backdrop(), at)) {
            Some(BackdropPart::Color(ColorPart::Square)) => Some(Cursor::Crosshair),
            Some(BackdropPart::Color(ColorPart::Code)) => Some(Cursor::TextBeam),
            _ => Some(Cursor::Arrow),
        }
    }

    pub fn backdrop_chrome(&self) -> Option<BackdropChrome> {
        let area = self.backdrop_area()?;

        Some(self.backdrop_look().chrome(area, &self.backdrop_panel, self.layers.backdrop()))
    }

    fn hover_backdrops(&mut self, at: Point) {
        let area = self.backdrop_area().filter(|_| self.backdrop_panel.held().is_none());
        let part = area.and_then(|area| self.backdrop_look().part_at(area, self.layers.backdrop(), at));

        if self.backdrop_panel.held().is_none() && part != self.backdrop_panel.hovered() {
            self.layers.end_step();
        }

        self.backdrop_panel.hover(part);
    }

    fn hovered_dial(&self) -> Option<(Dial, Backdrop)> {
        match (self.backdrop_panel.hovered(), self.backdrop_panel.held()) {
            (Some(BackdropPart::Dial(dial)), None) => self.layers.backdrop().map(|backdrop| (dial, backdrop)),
            _ => None,
        }
    }

    fn refresh_backdrops(&mut self) {
        let shown = ShownBackdrop {
            panel: self.backdrop_chrome(),
            dressed: self.layers.backdrop().zip(self.chosen_area()),
        };

        if shown.dressed != self.shown_backdrop.dressed {
            let changed = self.around_the_still_card(self.viewport);
            self.dirty_on_window.extend(changed);
        }

        if shown.panel != self.shown_backdrop.panel {
            let changed = match (&self.shown_backdrop.panel, &shown.panel) {
                (Some(before), Some(now)) => now.changed_since(before),
                (before, now) => before.iter().chain(now).map(|chrome| chrome.panel).collect(),
            };
            self.dirty_on_window.extend(changed);
        }

        self.shown_backdrop = shown;
    }

    fn cursor_on_colors(&self, at: Point) -> Option<Cursor> {
        if self.is_picking_at(at) {
            return Some(Cursor::Crosshair);
        }

        let area = self.color_area().filter(|area| area.contains(at) || self.color_panel.held().is_some())?;

        match self.color_panel.held().or_else(|| self.color_look().part_at(area, at)) {
            Some(ColorPart::Square) => Some(Cursor::Crosshair),
            Some(ColorPart::Code) => Some(Cursor::TextBeam),
            Some(ColorPart::Hue | ColorPart::Pick) | None => Some(Cursor::Arrow),
        }
    }

    fn color_look(&self) -> ColorLook<'_> {
        ColorLook {
            scale: self.scale,
            measure: self.chrome_measure.as_ref(),
            texts: self.texts,
            picking: [self.texts.color_picking, self.texts.color_picked],
        }
    }

    fn color_area(&self) -> Option<Rect> {
        let area = self.chosen_area().filter(|_| self.color_panel.is_open())?;
        let bar = self.toolbar_layout(area);
        let (_, button) = bar.buttons.iter().find(|(button, _)| *button == Button::AnyColor)?;
        let size = self.color_look().size();

        let at_the_end = Rect {
            left: bar.panel.right - size.width,
            right: bar.panel.right,
            ..*button
        };

        let anchor = Anchor { button: at_the_end, panel: bar.panel };

        Some(Rect::sized(self.bar.tip_origin(anchor, size, self.stage()), size))
    }

    fn color_chrome(&self) -> Option<ColorChrome> {
        let changes_a_drawing = self.restyled().is_some();

        self.color_area()
            .map(|area| self.color_look().chrome(area, &self.color_panel, (self.bar.look(), changes_a_drawing)))
    }

    fn refresh_colors(&mut self) {
        let colors = self.color_chrome();

        if colors == self.shown_colors {
            return;
        }

        let reach = self.scale.px(FORM_SHADOW);
        let panels = [&self.shown_colors, &colors].map(|shown| shown.as_ref().map(|colors| colors.panel));
        self.dirty_on_window.extend(panels.into_iter().flatten().map(|panel| panel.inflated(reach)));
        self.shown_colors = colors;
    }

    fn toggle_backing(&mut self, wanted: Backing) -> Reaction {
        let is_on = self.toolbar().is_active(Button::Backing(wanted));

        self.choose_backing([wanted, Backing::Bare][usize::from(is_on)])
    }

    fn choose_backing(&mut self, backing: Backing) -> Reaction {
        self.restyle(StyleChange { backing: Some(backing), ..StyleChange::default() });

        self.change_picked(|layer| {
            let backed = layer.editable_text().map(|text| Rc::new(text.on(backing)) as Layer);

            backed.unwrap_or_else(|| Rc::clone(layer))
        });

        self.edit_text(|text| *text = text.clone().on(backing));
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn choose_glass(&mut self, is_round: bool) -> Reaction {
        if self.toolbar().is_active(Button::Round(is_round)) {
            return Reaction::Continue;
        }

        self.toggle_extra(Extra::Round)
    }

    fn toggle_extra(&mut self, extra: Extra) -> Reaction {
        let extras = self.toolbar().shown_extras().toggled(extra);
        self.restyle(StyleChange { extras: Some(extras), ..StyleChange::default() });
        self.change_picked(|layer| layer.with_extras(extras).map_or_else(|| Rc::clone(layer), Rc::from));
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn restyle(&mut self, change: StyleChange) {
        self.choices = self.choices.styling(self.styled_tool(), change);
    }

    fn style(&self) -> Style {
        self.choices.style_of(self.styled_tool())
    }

    fn styled_tool(&self) -> Tool {
        let subject = self.subject().map(|subject| subject.tool).filter(|tool| *tool != Tool::Select);
        let gathered = self.gathering.group().first().map(|layer| layer.tool());

        subject.or(gathered).unwrap_or(self.choices.tool())
    }

    fn recolor_picked(&mut self) {
        let color = self.style().color;
        self.alter_picked(|layer| Rc::from(layer.recolored(color)), Layers::recolor);
        self.alter_gathered(|layer| Rc::from(layer.recolored(color)), Layers::recolor_all);
    }

    fn thicken_picked(&mut self, steps: i32) {
        let (by, text_measure) = (self.thickening(steps), Rc::clone(&self.text_measure));
        let measure = |text: &str, height: i32| text_measure.measure(text, height);
        self.alter_picked(|layer| Rc::from(layer.thickened(by, &measure)), Layers::thicken);
        self.refresh_toolbar();
    }

    fn nudge_picked(&mut self, by: Point) {
        let (bounds, text_measure) = (self.room_to_draw(), Rc::clone(&self.text_measure));
        let nudge = |layer: &Layer| {
            let shift = shift_between(layer.outlined(), layer.outlined().nudged(by, bounds));

            refit(layer, layer.bounds().translated(shift), text_measure.as_ref())
        };

        self.alter_picked(nudge, Layers::nudge);
    }

    fn change_picked(&mut self, change: impl FnOnce(&Layer) -> Layer) {
        self.alter_picked(change, Layers::replace);
    }

    fn alter_picked(&mut self, change: impl FnOnce(&Layer) -> Layer, keep: fn(&mut Layers, &Layer, Layer)) {
        let Some(layer) = self.picking.picked().cloned().filter(|_| !self.picking.is_editing()) else {
            return;
        };

        let changed = unless_alike(&layer, change(&layer));

        if Rc::ptr_eq(&layer, &changed) {
            return;
        }

        keep(&mut self.layers, &layer, Rc::clone(&changed));
        let bounds = self.picking.pick(changed);
        self.extend_outlines(bounds);
    }

    fn walk_history(&mut self, step: fn(&mut Layers) -> Vec<Rect>) -> Reaction {
        self.finish_editing();
        self.clear_picking();
        let changed = step(&mut self.layers);
        self.dirty.extend(changed);
        self.follow_the_assembly();
        self.show_kept_area();
        self.backdrop_panel.follow(self.layers.backdrop());
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn keep_area(&mut self) {
        self.layers.choose(self.chosen_area());
    }

    fn show_kept_area(&mut self) {
        let area = self.layers.area();

        if area == self.chosen_area() {
            return;
        }

        self.select(area);
    }

    fn step(&mut self, by: Point, modifiers: Modifiers) {
        if !self.gathering.is_empty() {
            let distance = PICKED_NUDGES[usize::from(modifiers.is_shift)];
            self.nudge_gathered(Point { x: by.x * distance, y: by.y * distance });
            return;
        }

        if self.picking.picked().is_some() {
            let distance = PICKED_NUDGES[usize::from(modifiers.is_shift)];
            self.nudge_picked(Point { x: by.x * distance, y: by.y * distance });
            return;
        }

        let Some(area) = self.chosen_area().filter(|_| !self.is_area_locked) else {
            return;
        };

        let stepped = if modifiers.is_shift { area.grown(by, self.bounds) } else { area.nudged(by, self.bounds) };
        self.select(Some(stepped));
        self.layers.nudge_area(self.chosen_area());
    }

    fn recall_older_area(&mut self) -> Reaction {
        if self.is_area_locked {
            return Reaction::Continue;
        }

        let found = self.recent.older(self.selection, self.bounds);
        self.show_recalled(found);

        Reaction::Continue
    }

    fn recall_newer_area(&mut self) -> Reaction {
        if self.is_area_locked {
            return Reaction::Continue;
        }

        let found = self.recent.newer(self.selection, self.bounds);
        self.show_recalled(found);

        Reaction::Continue
    }

    fn show_recalled(&mut self, found: Option<Recalled>) {
        let Some(found) = found else {
            return;
        };

        self.select(Some(found.1));
        self.keep_area();
        self.recent.recall(found);
        self.refresh_surroundings();
    }

    fn on_screen(&self, area: Rect) -> Option<Rect> {
        on_screen(area, self.bounds)
    }

    fn select(&mut self, selection: Option<Rect>) {
        let (window, before) = (self.hovered_window, self.chosen_area());
        self.show_window(None);
        self.set_hover(None);
        self.refresh_surroundings();
        self.selection = self.selecting.kept(self.selection, selection);
        self.is_area_locked &= self.chosen_area().is_some();
        self.follow_the_monitor();
        self.refresh_surroundings();
        self.refresh_change(before, self.chosen_area());
        self.show_window(window.filter(|_| self.is_pending_click()));
    }

    fn hover(&mut self, at: Point, modifiers: Modifiers) {
        let is_pointer_free = self.drag.is_none()
            && self.stroke.is_none()
            && !self.typing.is_typing()
            && !self.picking.is_editing()
            && !self.gathering.is_moving()
            && self.color_panel.held().is_none()
            && self.backdrop_panel.held().is_none()
            && self.carry.is_none()
            && !self.is_pulling_the_gap();
        let panel = self.form_panel();
        let part = panel.and_then(|panel| self.form_look().part_at(panel, at));
        let is_off_the_form = panel.is_none_or(|panel| !panel.contains(at)) && !self.is_for_a_panel(at);
        self.hover_panels(at);

        if self.size_form.hover(part) {
            self.refresh_form();
        }

        let hovered = self.control_at(at).filter(|_| is_pointer_free && is_off_the_form);
        let layer = self
            .shape_at(self.on_picture(at), modifiers)
            .filter(|_| is_pointer_free && is_off_the_form && hovered.is_none());
        let changed = self.picking.hover(layer);
        self.extend_outlines(changed);
        self.hover_window(at, modifiers);
        self.hover_code(at);
        self.hover_text(at);
        self.hover_cuts(at);
        self.hover_the_notice(Some(at));

        if hovered == self.bar_hover.hovered() {
            return;
        }

        self.set_hover(hovered);
    }

    fn hover_panels(&mut self, at: Point) {
        self.refresh_tip();
        let color_part = self.color_area().and_then(|area| self.color_look().part_at(area, at));
        self.color_panel.hover(color_part);
        self.hover_backdrops(at);
        self.hover_joins(at);
        self.is_panel_tip_shown &= self.hovered_panel_button().is_some();
        self.is_crop_tip_shown &= self.hovered_grip().is_some();
        self.refresh_tip();
    }

    fn hovered_panel_button(&self) -> Option<(&'static str, Rect)> {
        let of_the_colors = self.color_area().filter(|_| self.color_panel.hovered() == Some(ColorPart::Pick));
        let pick = of_the_colors.map(|area| (self.texts.color_from_capture, self.color_look().pick_area(area)));

        pick.or_else(|| {
            self.backdrop_look().hovered_button(self.backdrop_area()?, &self.backdrop_panel, self.layers.backdrop())
        })
        .or_else(|| self.hovered_join_button())
    }

    fn set_hover(&mut self, hovered: Option<Hovered>) {
        self.refresh_tip();
        let changed = self.bar_hover.point_at(hovered);
        self.dirty_on_window.extend(changed);
        self.refresh_tip();
    }

    fn hide_tip(&mut self) {
        self.hide_panel_tip();
        self.bar_hover.hide_tip();
    }

    fn hide_panel_tip(&mut self) {
        self.refresh_tip();
        self.is_panel_tip_shown = false;
        self.is_crop_tip_shown = false;
    }

    fn refresh_tip(&mut self) {
        let tip = self.chosen_area().and_then(|area| self.tip(area));
        self.dirty_on_window.extend(tip.map(|tip| tip.area));
    }

    fn settle_selection(&mut self, drag: Drag) {
        let Some(window) = self.clicked_window(drag) else {
            self.forget_empty_selection();
            return;
        };

        self.select(Some(window));
    }

    fn pulled(&self, drag: Drag, area: Rect) -> Rect {
        let slop = self.picture_px(CLICK_SLOP);
        let reach = self.picture_px(MAGNET_REACH);

        if area.width() <= slop && area.height() <= slop {
            return area;
        }

        let Some(mut targets) = self.targets.magnet_targets(area.inflated(reach)) else {
            return area;
        };

        targets.push(self.bounds);
        let shows = |target: Rect, at: Point| self.targets.shows(target, at);

        Magnet::new(&targets, reach, &shows).pulled(area, drag).moved_inside(self.bounds)
    }

    fn clicked_window(&self, drag: Drag) -> Option<Rect> {
        let Drag::Draw { anchor } = drag else {
            return None;
        };

        self.targets.target_at(anchor).filter(|_| self.is_a_click())
    }

    fn is_a_click(&self) -> bool {
        let slop = self.picture_px(CLICK_SLOP);

        self.selection.is_none_or(|area| area.width() <= slop && area.height() <= slop)
    }

    fn is_pending_click(&self) -> bool {
        matches!(self.drag, Some(Drag::Draw { .. })) && self.is_a_click()
    }

    fn lit_window(&self) -> Option<Rect> {
        self.hovered_window.filter(|_| self.is_a_click())
    }

    fn climb(&mut self, steps: i32) {
        let Some(target) = self.pointer_on_picture().and_then(|at| self.targets.climb(steps, at)) else {
            return;
        };

        self.show_window(Some(target));
    }

    fn light_under_pointer(&mut self) {
        let lit = self.targets.lit(self.pointer_on_picture());
        self.show_window(lit);
    }

    fn hover_window(&mut self, at: Point, modifiers: Modifiers) {
        let is_free = self.drag.is_none() && self.stroke.is_none() && !self.picking.is_editing();
        let selects_window = self.is_pending_click() || (is_free && self.press_selects_window(at, modifiers));
        self.targets.point_at(self.on_picture(at), selects_window);
        self.light_under_pointer();
    }

    fn press_selects_window(&self, at: Point, modifiers: Modifiers) -> bool {
        let Some(area) = self.chosen_area().filter(|_| !self.is_a_click()) else {
            return true;
        };

        let pixel = self.on_picture(at);
        let is_on_a_panel = self.is_on_toolbar(at) || self.is_on_the_text(at) || self.size_form.is_open();
        let is_on_a_control = is_on_a_panel || self.button_at(at).is_some();
        let is_outside = self.handle_under(area, pixel).is_none() && !is_on_a_control;

        self.tool.is_none() && is_outside && self.shape_at(pixel, modifiers).is_none()
    }

    fn is_off_the_picture(&self, at: Point) -> bool {
        self.is_on_toolbar(at) || self.is_on_the_chip(at) || !self.viewport.stage().contains(at)
    }

    fn is_on_toolbar(&self, at: Point) -> bool {
        let toolbar = self.chosen_area().and_then(|area| self.shown_toolbar(area));

        toolbar.is_some_and(|toolbar| toolbar.panel.contains(at))
    }

    fn show_window(&mut self, window: Option<Rect>) {
        if window == self.hovered_window {
            return;
        }

        let windows: Vec<Rect> = [self.hovered_window, window].into_iter().flatten().collect();
        let changed: Vec<Rect> = windows.iter().flat_map(|area| self.marked(*area)).collect();
        let labels: Vec<Rect> =
            windows.iter().filter(|_| self.is_a_click()).map(|area| self.label(*area).area).collect();
        self.dirty.extend(changed);
        self.dirty_on_window.extend(labels);
        self.hovered_window = window;
    }

    fn marked(&self, window: Rect) -> Vec<Rect> {
        if self.is_a_click() {
            return vec![window.inflated(self.picture_px(HANDLE_SIZE))];
        }

        let reach = self.picture_px(WINDOW_OUTLINE_REACH);

        window.inflated(reach).around_hole(window.inflated(-reach))
    }

    fn refresh_privacy(&mut self) {
        let privacy = ShownPrivacy {
            outlines: self.private_outlines(),
            search: self.data_search(),
        };

        if privacy == self.shown_privacy {
            return;
        }

        let outlines = [&self.shown_privacy, &privacy].into_iter().flat_map(|shown| &shown.outlines);
        let changed: Vec<Rect> = outlines.map(|outline| outline.inflated(self.scale.px(FIXED_LINE))).collect();
        self.dirty_on_window.extend(changed);
        self.refresh_toolbar();
        self.shown_privacy = privacy;
    }

    fn private_outlines(&self) -> Vec<Rect> {
        let around = |spot: Rect| self.shown(spot).inflated(self.scale.px(PRIVATE_GAP));

        self.to_hide().into_iter().map(around).collect()
    }

    fn coded_area(&self) -> Option<Rect> {
        let is_drawing = self.tool.is_some() || self.typing.is_typing() || !self.layers.shapes().is_empty();
        let is_busy = is_drawing || self.is_reading() || self.size_form.is_open();

        self.chosen_area().filter(|_| self.drag.is_none() && !is_busy)
    }

    fn told_code(&self) -> Option<&FoundCode> {
        self.coded_area().and_then(|area| self.codes.told_in(area))
    }

    fn code_outline(&self, code: Rect) -> Rect {
        self.shown(code).inflated(self.scale.px(CODE_GAP))
    }

    fn code_outlines(&self) -> Vec<Rect> {
        let codes = self.coded_area().into_iter().flat_map(|area| self.codes.inside(area));

        codes.map(|code| self.code_outline(code.area)).collect()
    }

    fn code_chip(&self) -> Option<CodeChip> {
        let (code, area) = (self.told_code()?, self.chosen_area()?);
        let taken = [self.toolbar_layout(area).panel, self.area_label(area).area];
        let chip = code.chip.clone().hovering(self.codes.hovered());

        Some(chip.placed(self.code_outline(code.area), self.stage(), &taken, self.scale.px(CODE_GAP)))
    }

    fn is_on_the_chip(&self, at: Point) -> bool {
        self.code_chip().is_some_and(|chip| chip.panel.contains(at))
    }

    fn hover_code(&mut self, at: Point) {
        let chip = self.code_chip().filter(|chip| chip.panel.contains(at));
        self.codes.hover(chip.as_ref().and_then(|chip| chip.action_at(at)));

        let under = self.coded_area().filter(|_| chip.is_none()).and_then(|area| {
            self.codes.inside(area).map(|code| code.area).find(|code| self.code_outline(*code).contains(at))
        });

        if let Some(code) = under {
            self.codes.point_at(code);
        }
    }

    fn refresh_codes(&mut self) {
        let codes = ShownCodes { outlines: self.code_outlines(), chip: self.code_chip() };

        if codes == self.shown_codes {
            return;
        }

        let line = self.scale.px(FIXED_LINE);
        let shadow = self.scale.px(FORM_SHADOW);

        for shown in [&self.shown_codes, &codes] {
            self.dirty_on_window.extend(shown.outlines.iter().map(|outline| outline.inflated(line)));
            self.dirty_on_window.extend(shown.chip.iter().map(|chip| chip.panel.inflated(shadow)));
        }

        self.shown_codes = codes;
    }

    fn refresh_measures(&mut self) {
        let measures = (self.is_measuring && !self.is_reading()).then(|| self.measured()).flatten();

        if measures == self.measures {
            return;
        }

        let reach = self.picture_px(HANDLE_SIZE);
        let shown = [&self.measures, &measures].into_iter().flatten();
        let changed: Vec<Rect> =
            shown.map(|measures| measures.bounds().union(measures.element()).inflated(reach)).collect();
        let label = self.lit_window().map(|window| self.label(window).area);
        self.dirty.extend(changed);
        self.dirty_on_window.extend(label);
        self.measures = measures;
    }

    fn measured(&self) -> Option<Measures> {
        let under_pointer = self.targets.window_under_pointer();
        let within = self.lit_window().and(under_pointer).or(self.chosen_area())?;
        let mut others = self.targets.elements_touching(within)?;
        let element = self.lit_window().or_else(|| self.innermost_of(&others, within))?;
        others.extend(under_pointer);
        let measure = |text: &str, height: i32| self.text_measure.measure(text, height);

        Some(Measures::new(element, &gaps(element, &others, within), within, self.scale, &measure))
    }

    fn innermost_of(&self, elements: &[Rect], area: Rect) -> Option<Rect> {
        let is_busy = self.drag.is_some() || self.stroke.is_some() || self.typing.is_typing();
        let pointer = self.pointer.filter(|at| !is_busy && !self.is_on_toolbar(*at))?;
        let at = self.on_picture(pointer);
        let inside = elements.iter().filter(|element| element.contains(at) && element.union(area) == area);

        inside.copied().min_by_key(|element| element.pixel_count())
    }

    fn measured_element(&self) -> Option<Rect> {
        self.measures.as_ref().map(|measures| self.shown(measures.element()))
    }

    fn refresh_loupe(&mut self) {
        let loupe = self.loupe();

        if loupe == self.shown_loupe {
            return;
        }

        let panels = [&self.shown_loupe, &loupe].map(|shown| shown.as_ref().map(|loupe| loupe.panel));
        self.dirty_on_window.extend(panels.into_iter().flatten());
        self.shown_loupe = loupe;
    }

    fn refresh_veil(&mut self) {
        let is_veiled = self.shapes().any(|shape| shape.spotlit().is_some());

        if is_veiled == self.is_veiled {
            return;
        }

        self.is_veiled = is_veiled;
        let veiled = self.taken_area();
        self.dirty.extend(veiled);
    }

    fn refresh_lenses(&mut self) {
        let is_changed = |detail: &Rect| self.dirty.iter().any(|area| area.intersection(*detail).is_some());
        let shows_a_change = |shape: &&(dyn Shape + 'static)| shape.detail().as_ref().is_some_and(is_changed);
        let lenses: Vec<Rect> = self.shapes().filter(shows_a_change).map(Shape::bounds).collect();
        self.dirty.extend(lenses);
    }

    fn refresh_paper(&mut self) {
        let (before, paper) = (self.viewport, self.paper());

        if before.paper() == paper {
            return;
        }

        let is_dressed_anew = self.shown_backdrop.dressed.map(|(backdrop, _)| backdrop) != self.layers.backdrop();
        let laid = before.around(paper);
        self.viewport = if is_dressed_anew { laid.showing_the_paper() } else { laid };
        let changed = self.around_the_still_card(before);
        self.dirty_on_window.extend(changed);
    }

    fn around_the_still_card(&self, before: Viewport) -> Vec<Rect> {
        let stage = self.stage();
        let dressed = self.shown_backdrop.dressed.zip(self.layers.backdrop().zip(self.chosen_area()));

        let still = dressed.filter(|((_, shown), (_, card))| {
            shown == card && before.area_on_window(*shown) == self.viewport.area_on_window(*card)
        });

        let kept = still.and_then(|((last, _), (backdrop, card))| {
            let corner = self.viewport.zoomed_length(last.corner.max(backdrop.corner)) + self.scale.px(CARD_EDGE);
            let inside = self.viewport.area_on_window(card).inflated(-corner);

            Some(inside).filter(|inside| !inside.is_empty())?.intersection(stage)
        });

        kept.map_or_else(|| vec![stage], |kept| stage.around_hole(kept))
    }

    fn forget_empty_selection(&mut self) {
        if self.chosen_area().is_none() {
            self.select(None);
        }
    }

    fn refresh_change(&mut self, before: Option<Rect>, after: Option<Rect>) {
        let reach = self.picture_px(HANDLE_SIZE);

        let changed = match (before, after) {
            (Some(before), Some(after)) => changed_band(before, after, reach),
            (Some(area), None) | (None, Some(area)) => vec![area.inflated(reach)],
            (None, None) => Vec::new(),
        };

        self.dirty.extend(changed);
    }

    fn refresh_surroundings(&mut self) {
        let label = self.chosen_area().map(|area| self.area_label(area).area);
        self.dirty_on_window.extend(label);
        self.refresh_toolbar();
    }

    fn refresh_toolbar(&mut self) {
        let Some(area) = self.chosen_area() else {
            return;
        };

        let toolbar = self.bar.reach(&self.place_of(area));
        self.dirty_on_window.push(toolbar);
    }

    fn chosen_area(&self) -> Option<Rect> {
        self.selection.filter(|area| !area.is_empty())
    }

    fn button_at(&self, at: Point) -> Option<Button> {
        self.control_at(at).map(|(button, _)| button)
    }

    fn control_at(&self, at: Point) -> Option<Hovered> {
        let area = self.chosen_area()?;
        let badge = self.labeled(area).and_then(|area| self.size_badge(area));
        let buttons = badge
            .map(|badge| [(Button::AreaLock(self.is_area_locked), badge.lock), (Button::ExactSize, badge.chevron)]);
        let on_badge = buttons.into_iter().flatten().find(|(_, button)| button.contains(at));

        on_badge.or_else(|| self.shown_toolbar(area)?.control_at(at))
    }

    fn toolbar(&self) -> ToolbarView<'_> {
        ToolbarView {
            bar: &self.bar,
            scale: self.scale,
            choices: self.choices,
            tool: self.tool,
            subject: self.subject(),
            style: self.style(),
            restyled: self.restyled(),
            layers: &self.layers,
            search: self.data_search(),
            hovered: self.bar_hover.hovered(),
            shows_backdrops: self.backdrop_panel.is_open(),
            shows_joining: self.is_joining(),
            seam: self.cutting.seam(),
            writing: self.typing.writing(),
        }
    }

    fn toolbar_layout(&self, area: Rect) -> Layout {
        self.toolbar().layout(&self.place_of(area))
    }

    fn shown_toolbar(&self, area: Rect) -> Option<Layout> {
        (!self.is_reading()).then(|| self.toolbar_layout(area))
    }

    fn place_of(&self, area: Rect) -> Place {
        let stage = self.stage();
        let left = self.side_area().map_or(stage.left, |panel| panel.left);

        Place {
            selection: self.in_view(area),
            bounds: Rect { left, ..stage },
        }
    }

    fn subject(&self) -> Option<Subject> {
        let typing = self.typing.text().map(|text| Subject { tool: text.tool(), is_picked: false });
        let picked = self.picking.picked().map(|layer| Subject { tool: layer.tool(), is_picked: true });
        let gathered = (!self.gathering.is_empty()).then_some(Subject { tool: Tool::Select, is_picked: true });
        let in_hand = self.tool.map(|tool| Subject { tool, is_picked: false });

        typing.or(picked).or(gathered).or(in_hand)
    }

    fn tip(&self, area: Rect) -> Option<Label> {
        self.panel_tip().or_else(|| self.bar_tip(area)).or_else(|| self.crop_tip(area))
    }

    fn panel_tip(&self) -> Option<Label> {
        let (name, place) = self.hovered_panel_button().filter(|_| self.is_panel_tip_shown)?;
        let anchor = Anchor { button: place, panel: place };
        let bounds = self.side_area().map_or(self.stage(), |area| area.union(self.stage()));
        let tip = self.tip_saying(name.to_owned());
        let origin = Floating.tip_origin(anchor, tip.area.size(), self.scale.px(PANEL_TIP_GAP), bounds);

        Some(Label { area: Rect::sized(origin, tip.area.size()), ..tip })
    }

    fn tip_saying(&self, text: String) -> Label {
        if self.is_in_an_editor() {
            return chrome::editor_tip(text, self.chrome_measure.as_ref(), self.scale);
        }

        Label {
            area: Rect::sized(Point::default(), self.label_size(&text)),
            text,
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        }
    }

    fn told_about(&self, button: Button) -> String {
        let told = if self.toolbar().is_enabled(button) { tip_text } else { blocked_tip };
        let tip = told(button, self.texts);

        let others = match button {
            Button::Tool(tool) if self.is_in_an_editor() => with_others_like(tip, tool, self.texts),
            _ => None,
        };

        others.unwrap_or_else(|| with_shift_hint(tip, button, self.texts))
    }

    fn crop_tip(&self, area: Rect) -> Option<Label> {
        let handle = self.hovered_grip().filter(|_| self.is_crop_tip_shown)?;
        let at = handle.point_on(self.shown(area));
        let grip = Rect::spanning(at, at).inflated(self.scale.px(GRIP_REACH));
        let tip = self.tip_saying(self.texts.drag_to_crop.to_owned());
        let anchor = Anchor { button: grip, panel: grip };
        let origin = Floating.tip_origin(anchor, tip.area.size(), self.scale.px(PANEL_TIP_GAP), self.stage());

        Some(Label { area: Rect::sized(origin, tip.area.size()), ..tip })
    }

    fn hovered_grip(&self) -> Option<Handle> {
        let is_free = self.is_in_an_editor() && self.drag.is_none() && !self.is_rearranging();
        let at = self.pointer.filter(|at| is_free && self.viewport.stage().contains(*at))?;
        let handle = self.handle_under(self.chosen_area()?, self.on_picture(at))?;

        Some(handle).filter(|handle| *handle != Handle::BODY && !self.is_off_the_picture(at))
    }

    fn bar_tip(&self, area: Rect) -> Option<Label> {
        let has_panel_open = self.color_panel.is_open() || self.size_form.is_open();
        let (button, place) = self.bar_hover.tip_on().filter(|_| !has_panel_open)?;
        let anchor = Anchor { button: place, panel: self.panel_around(area, place) };
        let tip = self.tip_saying(self.told_about(button));
        let origin = self.bar.tip_origin(anchor, tip.area.size(), self.stage());

        Some(Label { area: Rect::sized(origin, tip.area.size()), ..tip })
    }

    fn panel_around(&self, area: Rect, place: Rect) -> Rect {
        let toolbar = self.toolbar_layout(area).panel;

        Some(toolbar).filter(|panel| panel.contains(place.origin())).unwrap_or(place)
    }

    fn restyled(&self) -> Option<&dyn Shape> {
        let typing = self.typing.text().map(|text| text as &dyn Shape);

        let gathered = self.gathering.group().first();

        typing.or(self.picking.picked().or(gathered).map(Rc::as_ref))
    }

    fn label_text(&self, area: Rect) -> String {
        format!("{} × {}{}", area.width(), area.height(), self.recent.mark(self.selection, area))
    }

    fn label(&self, area: Rect) -> Label {
        let text = self.label_text(area);
        let size = self.label_size(&text);
        let origin = label_origin(self.in_view(area), size, self.scale.px(LABEL_GAP), self.stage());

        Label {
            text,
            area: Rect::sized(origin, size),
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        }
    }

    fn in_view(&self, area: Rect) -> Rect {
        self.shown(area).intersection(self.stage()).unwrap_or(self.stage())
    }

    fn stage(&self) -> Rect {
        self.monitor.map_or(self.viewport.stage(), |monitor| monitor.area)
    }

    fn new_bar(&self) -> Bar {
        Bar::new(self.scale, &ChromeText { measure: Rc::clone(&self.chrome_measure), texts: self.texts })
    }

    fn follow_the_monitor(&mut self) {
        let under_the_pointer = self.pointer.map(|at| Rect::sized(at, ONE_PIXEL));

        let Some(area) = self.chosen_area().or(under_the_pointer) else {
            return;
        };

        let shared = |monitor: &Monitor| monitor.area.intersection(area).map_or(0, |part| part.width() * part.height());
        let holding = self.monitors.iter().copied().filter(|monitor| shared(monitor) > 0).max_by_key(shared);

        let Some(monitor) = holding.filter(|_| holding != self.monitor) else {
            return;
        };

        self.monitor = holding;
        self.scale = monitor.scale;
        self.bar = self.new_bar();
        self.dirty_on_window.push(self.viewport.stage());
    }

    fn shown(&self, area: Rect) -> Rect {
        self.viewport.area_on_window(area)
    }

    fn on_picture(&self, at: Point) -> Point {
        self.viewport.on_picture(at)
    }

    fn pointer_on_picture(&self) -> Option<Point> {
        self.pointer.map(|at| self.on_picture(at))
    }

    fn picture_px(&self, logical: i32) -> i32 {
        self.viewport.length_on_picture(self.scale.px(logical))
    }

    fn label_size(&self, text: &str) -> Size {
        chrome::label_size(text, self.chrome_measure.as_ref(), self.scale)
    }

    fn ink(&self) -> Ink {
        drawing_sizes::ink(self.style(), self.scale)
    }

    fn thickening(&self, steps: i32) -> Thickening {
        drawing_sizes::thickening(steps, self.scale)
    }

    fn font(&self) -> Font {
        drawing_sizes::font(self.style(), self.scale)
    }
}

fn redrawn(mut shape: Box<dyn Shape>, area: Rect) -> Box<dyn Shape> {
    let [_, _, to, _] = area.corners();
    shape.extend(to);

    shape
}

fn pulled_to(layer: &Layer, (grab, to): (Point, Point), room: Rect) -> Option<Layer> {
    if grab == to {
        return layer.detail().map(|_| Rc::clone(layer));
    }

    layer.pulled(grab, to, room).map(Rc::from)
}

fn changed_band(before: Rect, after: Rect, reach: i32) -> Vec<Rect> {
    let outer = before.union(after).inflated(reach);
    let kept = before.intersection(after).map(|kept| kept.inflated(-reach)).filter(|kept| !kept.is_empty());

    kept.map_or_else(|| vec![outer], |kept| outer.around_hole(kept))
}

fn shift_between(from: Rect, to: Rect) -> Point {
    to.origin().translated(from.origin().opposite())
}

fn unless_alike(layer: &Layer, changed: Layer) -> Layer {
    if changed.noted() == layer.noted() {
        return Rc::clone(layer);
    }

    changed
}

fn refit(layer: &Layer, bounds: Rect, text_measure: &dyn TextMeasure) -> Layer {
    if layer.bounds() == bounds {
        return Rc::clone(layer);
    }

    let measure = |text: &str, height: i32| text_measure.measure(text, height);

    Rc::from(layer.reshaped(bounds, &measure))
}

fn reframe(layer: &Layer, frame: Rect, text_measure: &dyn TextMeasure) -> Layer {
    if layer.frame() == frame {
        return Rc::clone(layer);
    }

    let measure = |text: &str, height: i32| text_measure.measure(text, height);

    Rc::from(layer.framed(frame, &measure))
}

fn with_end_at(layer: &Layer, end: usize, to: Point) -> Layer {
    let is_in_place = layer.ends().is_some_and(|ends| ends.get(end) == Some(&to));

    if is_in_place {
        return Rc::clone(layer);
    }

    layer.with_end(end, to).map_or_else(|| Rc::clone(layer), Rc::from)
}

fn with_pointer_at(layer: &Layer, to: Point) -> Layer {
    if layer.pointer() == Some(to) {
        return Rc::clone(layer);
    }

    layer.with_pointer(to).map_or_else(|| Rc::clone(layer), Rc::from)
}

fn room_beside(at: Point, areas: [Rect; 2]) -> i32 {
    let [area, around] = areas.map(|area| area.right);

    [around, area][usize::from(at.x < area)] - at.x
}

fn is_needed_in(shown: Rect, shape: &dyn Shape) -> bool {
    shape.bounds().intersection(shown).is_some() || shape.spotlit().is_some() || shape.number().is_some()
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::{
        application::{
            chrome::{TIP_GAP, ToolbarChrome},
            code_chip::CodeAction,
            ports::FoundElement,
            size_form::FormChrome,
            viewport::{ACTUAL_SIZE, Viewport},
        },
        domain::{
            backdrop::OWN,
            elements::Element,
            private_data::Word,
            shapes::{
                Color, Extras,
                tests::{Drawn, colors_of, drawing_of},
            },
            texts::PORTUGUESE,
            toolbar::{self, BarLook},
        },
    };

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    pub(super) const AREA: Rect = Rect { left: 400, top: 100, right: 1000, bottom: 500 };
    const PEN: Button = Button::Tool(Tool::Stroke(Stroke::Pen));
    const TEXT: Button = Button::Tool(Tool::Text);
    const LINE: Button = Button::Tool(Tool::Stroke(Stroke::Line));
    pub(super) const NO_MODIFIERS: Modifiers = Modifiers { is_control: false, is_shift: false };
    pub(super) const CONTROL: Modifiers = Modifiers { is_control: true, is_shift: false };
    const SHIFT: Modifiers = Modifiers { is_control: false, is_shift: true };
    pub(super) const CONTROL_SHIFT: Modifiers = Modifiers { is_control: true, is_shift: true };

    pub(super) struct HalfHeightPerCharacter;

    impl TextMeasure for HalfHeightPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            let lines = text.split('\n');
            let longest = lines.clone().map(|line| line.chars().count()).max().unwrap_or_default();

            Size {
                width: longest as i32 * height / 2,
                height: lines.count() as i32 * height,
            }
        }
    }

    pub(super) fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    pub(super) fn pin_being_drawn_on(picture: Size) -> CaptureSession {
        let whole = Rect::sized(Point::default(), picture);
        let stage = Rect { left: 267, top: 36, right: 1267, bottom: 836 };
        let mut session = fresh_on(whole);
        session.draw_on_the_picture(Drawings::default());
        session.draw_on_a_pin();
        session.look_through(Viewport::of_a_pin(picture, stage, Scale::from_dpi(96)).framed_on(stage));
        session.preselect(whole);

        session
    }

    pub(super) fn drag(session: &mut CaptureSession, from: Point, to: Point) {
        session.press(from, NO_MODIFIERS);
        session.move_to(to, NO_MODIFIERS);
        session.release();
    }

    fn fresh() -> CaptureSession {
        fresh_on(SCREEN)
    }

    fn fresh_on(bounds: Rect) -> CaptureSession {
        let measure = Rc::new(HalfHeightPerCharacter);

        CaptureSession::new(bounds, Scale::from_dpi(96), measure.clone(), ChromeText { measure, texts: &PORTUGUESE })
    }

    pub(super) fn selected() -> CaptureSession {
        let mut session = fresh();
        drag(&mut session, AREA.origin(), point(AREA.right, AREA.bottom));

        session
    }

    const ROUNDING: i32 = 8;
    const LAPTOP: Monitor = Monitor { area: SCREEN, scale: Scale::from_dpi(96) };

    fn on_two_monitors() -> (CaptureSession, Monitor) {
        let below = Rect {
            top: SCREEN.bottom,
            bottom: SCREEN.bottom + 1200,
            right: SCREEN.right + 600,
            ..SCREEN
        };
        let zoomed = Monitor { area: below, scale: Scale::from_dpi(144) };
        let mut session = fresh_on(SCREEN.union(below));
        session.keep_monitors(vec![LAPTOP, zoomed]);

        (session, zoomed)
    }

    pub(super) fn click(session: &mut CaptureSession, button: Button) -> Reaction {
        if area_of(session, button) == Rect::default() {
            return choose_beside_its_family(session, button);
        }

        let reaction = session.press(center_of(session, button), NO_MODIFIERS);
        session.release();

        reaction
    }

    fn choose_beside_its_family(session: &mut CaptureSession, button: Button) -> Reaction {
        let Button::Tool(tool) = button else { panic!("{button:?} is not on the bar") };
        let options = toolbar::option_slots(Subject { tool, is_picked: false }).concat();
        let mut siblings = options.into_iter().filter_map(|option| match option {
            Button::Variant(variant) => Some(variant),
            _ => None,
        });
        let face = siblings.rfind(|variant| *variant != tool).unwrap();

        if session.tool != Some(face) {
            click(session, Button::Tool(face));
        }

        click(session, Button::Variant(tool))
    }

    pub(super) fn center_of(session: &CaptureSession, button: Button) -> Point {
        let area = area_of(session, button);

        point((area.left + area.right) / 2, (area.top + area.bottom) / 2)
    }

    fn area_of(session: &CaptureSession, button: Button) -> Rect {
        let Some(chrome) = session.chrome() else {
            return Rect::default();
        };

        let items = chrome.toolbar.map(|toolbar| toolbar.items).unwrap_or_default();
        let found = items.into_iter().find(|item| item.button == button);

        found.map(|item| item.area).unwrap_or_default()
    }

    fn bar_of(session: &CaptureSession) -> ToolbarChrome {
        session.chrome().and_then(|chrome| chrome.toolbar).unwrap()
    }

    fn toolbar_buttons(session: &CaptureSession) -> Vec<Button> {
        bar_of(session).items.iter().map(|item| item.button).collect()
    }

    fn tip(session: &CaptureSession) -> Option<Label> {
        session.chrome().and_then(|chrome| chrome.tip)
    }

    fn label_text(session: &CaptureSession) -> String {
        session.chrome().and_then(|chrome| chrome.label).map(|label| label.text).unwrap_or_default()
    }

    #[test]
    fn the_toolbar_stays_inside_the_monitor_of_the_area_and_has_its_scale() {
        let (mut session, zoomed) = on_two_monitors();
        session.preselect(AREA);
        let on_the_laptop = session.chrome().unwrap();
        session.preselect(zoomed.area);
        let below = session.chrome().unwrap();
        let (small, large) = (on_the_laptop.toolbar.unwrap().panel, below.toolbar.unwrap().panel);

        assert_eq!(small.intersection(LAPTOP.area), Some(small));
        assert_eq!(large.intersection(zoomed.area), Some(large));
        assert!((small.height() * 3 - large.height() * 2).abs() <= ROUNDING, "{small:?} {large:?}");
        assert_eq!(below.label.unwrap().text_height * 2, on_the_laptop.label.unwrap().text_height * 3);
    }

    #[test]
    fn an_area_over_two_monitors_takes_the_one_that_holds_most_of_it() {
        let (mut session, zoomed) = on_two_monitors();
        let (edge, scale) = (SCREEN.bottom, |session: &CaptureSession| session.scale());
        session.preselect(Rect { left: 10, top: edge - 200, right: 400, bottom: edge + 100 });
        assert_eq!(scale(&session), LAPTOP.scale);

        session.take_dirty();
        session.preselect(Rect { left: 10, top: edge - 100, right: 400, bottom: edge + 200 });
        assert_eq!(scale(&session), zoomed.scale);
        assert!(session.take_dirty().contains(&SCREEN.union(zoomed.area)));
    }

    #[test]
    fn before_an_area_the_magnifier_has_the_scale_of_the_monitor_under_the_pointer() {
        let (mut session, zoomed) = on_two_monitors();
        session.move_to(point(5, 5), NO_MODIFIERS);
        let small = session.loupe().unwrap().panel;
        session.move_to(zoomed.area.center(), NO_MODIFIERS);
        let large = session.loupe().unwrap().panel;

        assert!(large.width() > small.width());
        assert_eq!(large.intersection(zoomed.area), Some(large));
    }

    #[test]
    fn a_preselected_area_is_kept_inside_the_screen_and_shows_the_toolbar() {
        let mut session = fresh();
        session.preselect(Rect { left: -50, top: 100, right: 300, bottom: 400 });

        assert_eq!(session.selection(), Some(Rect { left: 0, top: 100, right: 300, bottom: 400 }));
        assert!(session.chrome().is_some_and(|chrome| chrome.toolbar.is_some()));
    }

    #[test]
    fn a_preselected_area_off_the_screen_selects_nothing() {
        let mut session = fresh();
        session.preselect(Rect { left: -500, top: 0, right: -10, bottom: 100 });

        assert_eq!(session.selection(), None);
    }

    #[test]
    fn dragging_selects_an_area_and_reports_where_to_repaint() {
        let mut session = selected();

        assert_eq!(session.selection(), Some(AREA));
        assert!(!session.take_dirty().is_empty());
        assert!(session.take_dirty().is_empty());
    }

    #[test]
    fn a_click_without_dragging_selects_nothing() {
        let mut session = fresh();
        session.press(point(50, 50), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), None);
        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Continue);
    }

    #[test]
    fn a_pen_stroke_is_kept_and_can_be_undone_and_redone() {
        let mut session = selected();
        click(&mut session, PEN);
        drag(&mut session, point(500, 200), point(600, 300));

        assert_eq!(session.shapes().count(), 1);
        assert_eq!(session.key(Key::Z, CONTROL), Reaction::Continue);
        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.key(Key::Y, CONTROL), Reaction::Continue);
        assert_eq!(session.shapes().count(), 1);
    }

    fn three_lines_and_the_select_tool() -> CaptureSession {
        let mut session = selected();
        session.key(Key::L, NO_MODIFIERS);
        drag(&mut session, point(450, 150), point(500, 150));
        drag(&mut session, point(450, 200), point(500, 200));
        drag(&mut session, point(800, 400), point(900, 400));
        session.key(Key::V, NO_MODIFIERS);

        session
    }

    fn bounds_of_shapes(session: &CaptureSession) -> Vec<Rect> {
        session.layers.shapes().iter().map(|layer| layer.bounds()).collect()
    }

    #[test]
    fn the_outline_of_each_drawing_hides_while_the_group_is_dragged_and_returns_on_release() {
        let mut session = three_lines_and_the_select_tool();
        drag(&mut session, point(420, 120), point(600, 260));
        session.press(point(475, 150), NO_MODIFIERS);

        assert_eq!(session.chrome().unwrap().gathered_outlines.len(), 2);

        session.move_to(point(475, 190), NO_MODIFIERS);
        let chrome = session.chrome().unwrap();

        assert!(chrome.gathered_outlines.is_empty());
        assert!(chrome.gathered_frame.is_some());

        session.take_dirty();
        session.release();
        let outlines = session.chrome().unwrap().gathered_outlines;
        let dirty = session.take_dirty();

        assert_eq!(outlines.len(), 2);
        assert!(outlines.iter().all(|outline| dirty.iter().any(|area| area.union(*outline) == *area)));
    }

    #[test]
    fn a_marquee_picks_the_shapes_wholly_inside_it_and_they_move_together_in_one_undo_step() {
        let mut session = three_lines_and_the_select_tool();
        let before = bounds_of_shapes(&session);
        drag(&mut session, point(420, 120), point(600, 260));

        assert_eq!(session.gathering.group().len(), 2);
        assert_eq!(session.chrome().unwrap().gathered_outlines.len(), 2);

        drag(&mut session, point(475, 150), point(475, 190));
        let after = bounds_of_shapes(&session);

        assert_eq!(after[..2], before[..2].iter().map(|bounds| bounds.translated(point(0, 40))).collect::<Vec<_>>());
        assert_eq!(after[2], before[2]);

        session.key(Key::Z, CONTROL);

        assert_eq!(bounds_of_shapes(&session), before);
    }

    #[test]
    fn control_a_with_the_select_tool_picks_every_drawing_and_does_nothing_with_another_tool() {
        let mut session = three_lines_and_the_select_tool();
        session.key(Key::A, CONTROL);

        assert_eq!(session.gathering.group().len(), 3);

        session.step_back();
        session.key(Key::L, NO_MODIFIERS);
        session.key(Key::A, CONTROL);

        assert!(session.gathering.group().is_empty());
        assert_eq!(session.tool, Some(Tool::Stroke(Stroke::Line)));
    }

    #[test]
    fn control_d_copies_the_chosen_drawings_on_top_a_little_aside_and_picks_the_copies_in_one_undo_step() {
        let mut session = three_lines_and_the_select_tool();
        drag(&mut session, point(420, 120), point(600, 260));
        let originals = bounds_of_shapes(&session)[..2].to_vec();
        session.key(Key::D, CONTROL);
        let shift = session.picture_px(DUPLICATE_OFFSET);
        let copies: Vec<Rect> = originals.iter().map(|bounds| bounds.translated(point(shift, shift))).collect();

        assert_eq!(bounds_of_shapes(&session)[3..], copies);
        assert_eq!(session.gathering.group().iter().map(|layer| layer.bounds()).collect::<Vec<_>>(), copies);

        session.key(Key::Z, CONTROL);

        assert_eq!(bounds_of_shapes(&session).len(), 3);
    }

    #[test]
    fn tab_picks_the_drawings_one_by_one_and_shift_tab_walks_back_around_the_ends() {
        let mut session = three_lines_and_the_select_tool();
        let shapes = bounds_of_shapes(&session);
        let picked = |session: &CaptureSession| session.picking.picked().map(|layer| layer.bounds());
        session.key(Key::Tab, NO_MODIFIERS);
        let first = picked(&session);
        session.key(Key::Tab, NO_MODIFIERS);
        session.key(Key::Tab, NO_MODIFIERS);
        session.key(Key::Tab, NO_MODIFIERS);
        let around = picked(&session);
        session.key(Key::Tab, SHIFT);

        assert_eq!([first, around, picked(&session)], [Some(shapes[0]), Some(shapes[0]), Some(shapes[2])]);
    }

    #[test]
    fn brackets_bring_the_picked_drawing_to_the_front_or_send_it_back_and_keep_it_picked() {
        let mut session = three_lines_and_the_select_tool();
        let shapes = bounds_of_shapes(&session);
        session.key(Key::Tab, NO_MODIFIERS);
        session.key(Key::CloseBracket, CONTROL);
        let in_front = bounds_of_shapes(&session);
        session.key(Key::OpenBracket, CONTROL);

        assert_eq!(in_front, [shapes[1], shapes[2], shapes[0]]);
        assert_eq!(bounds_of_shapes(&session), shapes);
        assert_eq!(session.picking.picked().map(|layer| layer.bounds()), Some(shapes[0]));
    }

    #[test]
    fn a_moving_group_lights_no_shape_left_where_it_was() {
        let mut session = three_lines_and_the_select_tool();
        drag(&mut session, point(420, 120), point(600, 260));
        session.press(point(475, 150), NO_MODIFIERS);
        session.move_to(point(475, 152), NO_MODIFIERS);

        assert_eq!(session.chrome().unwrap().hovered_outline, None);

        session.release();
        session.key(Key::Down, NO_MODIFIERS);

        assert_eq!(session.chrome().unwrap().hovered_outline, None);
    }

    #[test]
    fn a_marquee_over_part_of_a_shape_takes_it_and_a_click_on_nothing_takes_none() {
        let mut session = three_lines_and_the_select_tool();
        drag(&mut session, point(420, 120), point(470, 210));

        assert_eq!(session.gathering.group().len(), 2);

        drag(&mut session, point(700, 300), point(701, 301));

        assert!(session.gathering.is_empty() && session.picking.picked().is_none());
    }

    #[test]
    fn the_group_moves_from_anywhere_inside_its_frame() {
        let mut session = three_lines_and_the_select_tool();
        let before = bounds_of_shapes(&session);
        drag(&mut session, point(420, 120), point(600, 260));

        assert_eq!(session.cursor_at(point(475, 175), NO_MODIFIERS), Cursor::Move);

        drag(&mut session, point(475, 175), point(475, 215));

        assert_eq!(bounds_of_shapes(&session)[1], before[1].translated(point(0, 40)));
    }

    #[test]
    fn shift_click_adds_a_shape_to_the_one_picked_and_delete_removes_both_in_one_step() {
        let mut session = three_lines_and_the_select_tool();
        session.press(point(475, 150), NO_MODIFIERS);
        session.release();
        session.press(point(850, 400), SHIFT);
        session.release();

        assert_eq!(session.gathering.group().len(), 2);

        session.key(Key::Delete, NO_MODIFIERS);

        assert_eq!(session.layers.shapes().len(), 1);

        session.key(Key::Z, CONTROL);

        assert_eq!(session.layers.shapes().len(), 3);
    }

    #[test]
    fn a_marquee_around_one_shape_picks_it_alone_with_its_handles() {
        let mut session = three_lines_and_the_select_tool();
        drag(&mut session, point(780, 380), point(920, 420));

        assert!(session.gathering.is_empty());
        assert!(session.picking.picked().is_some());
    }

    #[test]
    fn a_color_chosen_for_a_group_paints_every_shape_in_it() {
        let mut session = three_lines_and_the_select_tool();
        drag(&mut session, point(420, 120), point(600, 260));
        click(&mut session, Button::Color(3));
        let colors: Vec<_> = session.layers.shapes().iter().map(|layer| layer.color()).collect();

        assert_eq!(colors[..2], [Some(PALETTE[3]); 2]);
        assert_ne!(colors[2], Some(PALETTE[3]));
    }

    #[test]
    fn undo_and_redo_walk_through_the_areas_chosen_and_the_drawings_between_them() {
        let mut session = selected();
        let other = Rect { left: 100, top: 550, right: 300, bottom: 700 };
        drag(&mut session, other.origin(), point(other.right, other.bottom));
        click(&mut session, PEN);
        drag(&mut session, point(150, 600), point(250, 650));
        session.key(Key::Escape, NO_MODIFIERS);
        session.key(Key::Right, NO_MODIFIERS);
        let nudged = Rect { left: 101, top: 550, right: 301, bottom: 700 };

        assert_eq!(session.selection(), Some(nudged));

        session.key(Key::Z, CONTROL);
        assert_eq!((session.selection(), session.shapes().count()), (Some(other), 1));
        session.key(Key::Z, CONTROL);
        assert_eq!((session.selection(), session.shapes().count()), (Some(other), 0));
        session.key(Key::Z, CONTROL);
        assert_eq!(session.selection(), Some(AREA));
        session.key(Key::Z, CONTROL);
        assert_eq!(session.selection(), Some(AREA));

        session.key(Key::Y, CONTROL);
        session.key(Key::Y, CONTROL);
        session.key(Key::Y, CONTROL);
        assert_eq!((session.selection(), session.shapes().count()), (Some(nudged), 1));
    }

    #[test]
    fn arrow_keys_in_a_row_on_the_area_are_undone_in_one_step_apart_from_those_on_a_shape() {
        let mut session = with_line();
        session.key(Key::Escape, NO_MODIFIERS);
        session.key(Key::Left, NO_MODIFIERS);
        session.key(Key::Left, SHIFT);
        session.key(Key::Up, NO_MODIFIERS);
        let moved = session.selection();
        session.press(point(600, 200), NO_MODIFIERS);
        session.release();
        let drawn = shape_bounds(&session);
        session.key(Key::Right, NO_MODIFIERS);
        session.key(Key::Right, NO_MODIFIERS);
        session.key(Key::Z, CONTROL);

        assert_eq!((session.selection(), shape_bounds(&session)), (moved, drawn));

        session.key(Key::Z, CONTROL);
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn an_area_taken_away_with_the_right_button_comes_back_on_undo() {
        let mut session = selected();
        session.step_back();

        assert_eq!(session.selection(), None);

        session.key(Key::Z, CONTROL);
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn s_lights_an_area_and_darkens_the_rest_of_the_selection_until_it_is_undone() {
        let mut session = selected();
        session.take_dirty();
        session.key(Key::S, NO_MODIFIERS);
        drag(&mut session, point(500, 200), point(600, 300));
        let lit = Rect { left: 500, top: 200, right: 600, bottom: 300 };

        assert!(session.take_dirty().contains(&AREA));
        assert_eq!(session.veiled(AREA), AREA.around_hole(lit));

        session.key(Key::Z, CONTROL);

        assert!(session.take_dirty().contains(&AREA));
        assert!(session.veiled(AREA).is_empty());
    }

    #[test]
    fn a_spotlight_drawn_inside_another_leaves_both_lit() {
        let mut session = selected();
        session.key(Key::S, NO_MODIFIERS);
        drag(&mut session, point(500, 200), point(600, 300));
        drag(&mut session, point(550, 250), point(700, 400));
        let veiled = session.veiled(AREA);
        let is_dark = |at: Point| veiled.iter().any(|band| band.contains(at));

        assert_eq!(session.shapes().count(), 2);
        assert!(!is_dark(point(520, 220)));
        assert!(!is_dark(point(680, 380)));
        assert!(is_dark(point(450, 450)));
    }

    #[test]
    fn shift_keeps_the_proportions_while_resizing() {
        let mut session = selected();
        session.press(point(AREA.right, AREA.bottom), NO_MODIFIERS);
        session.move_to(point(1300, 520), SHIFT);
        session.release();

        assert_eq!(session.selection(), Some(Rect { right: 1300, bottom: 700, ..AREA }));
    }

    #[test]
    fn a_tool_ignores_presses_outside_the_selection_but_still_resizes_it() {
        let mut session = selected();
        click(&mut session, PEN);
        drag(&mut session, point(1500, 800), point(1600, 900));
        drag(&mut session, point(AREA.right, 300), point(1200, 300));

        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.selection(), Some(Rect { right: 1200, ..AREA }));
    }

    #[test]
    fn escape_ends_typing_then_puts_the_tool_down_then_cancels() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();

        assert!(session.chrome().is_some_and(|chrome| chrome.typing.is_some()));

        for unit in "hi".encode_utf16() {
            session.type_unit(unit);
        }

        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.chrome().and_then(|chrome| chrome.typing), None);
        assert_eq!(session.shapes().count(), 1);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(label_text(&session), "600 × 400");

        session.key(Key::Z, CONTROL);

        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Cancel));
    }

    const ONE_DISCARDED: &str = "Feche de novo (Esc) para descartar o desenho";

    fn notice_text(session: &CaptureSession) -> Option<&str> {
        session.notice().map(|notice| notice.words.text.as_str())
    }

    #[test]
    fn closing_with_drawings_asks_once_and_the_second_time_closes() {
        let mut session = with_line();
        session.key(Key::Escape, NO_MODIFIERS);
        session.take_dirty();

        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(notice_text(&session), Some(ONE_DISCARDED));

        let notice = session.notice().map(|notice| notice.area).unwrap_or_default();

        assert!(session.take_dirty().contains(&notice));
        assert_eq!(session.shapes().count(), 1);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn the_close_button_asks_too_and_counts_the_drawings() {
        let mut session = with_line();
        drag(&mut session, point(500, 350), point(700, 350));

        assert_eq!(click(&mut session, Button::Close), Reaction::Continue);
        assert_eq!(notice_text(&session), Some("Feche de novo (Esc) para descartar 2 desenhos"));

        session.show_tip();

        assert_eq!(tip(&session), None);
        assert_eq!(click(&mut session, Button::Close), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn going_on_drawing_after_the_warning_takes_it_away_and_the_next_closing_asks_again() {
        let mut session = with_line();
        click(&mut session, Button::Close);
        let notice = session.notice().map(|notice| notice.area).unwrap_or_default();
        session.take_dirty();
        drag(&mut session, point(500, 350), point(700, 350));

        assert_eq!(session.notice(), None);
        assert!(session.take_dirty().contains(&notice));
        assert_eq!(click(&mut session, Button::Close), Reaction::Continue);

        session.key(Key::P, NO_MODIFIERS);

        assert_eq!(session.notice(), None);
    }

    #[test]
    fn the_warning_stays_on_the_screen_next_to_the_toolbar() {
        let mut session = with_line();
        click(&mut session, Button::Close);
        let notice = session.notice().map(|notice| notice.area).unwrap_or_default();
        let toolbar = bar_of(&session).panel;

        assert_eq!(notice.top, toolbar.bottom + TIP_GAP);
        assert!((notice.left + notice.right - toolbar.left - toolbar.right).abs() <= 1);
        assert_eq!(notice.union(SCREEN), SCREEN);
    }

    #[test]
    fn quitting_warns_of_unsaved_drawings_even_on_a_pin_and_not_of_saved_ones() {
        let mut on_a_pin = editing(actual_size());
        on_a_pin.draw_on_a_pin();
        on_a_pin.key(Key::R, NO_MODIFIERS);
        drag(&mut on_a_pin, point(300, 200), point(380, 260));
        let mut saved = with_line();
        saved.keep_as_saved();

        assert!(on_a_pin.warn_before_closing() && on_a_pin.warn_before_closing());
        assert_eq!(notice_text(&on_a_pin), Some("Fechar de novo descarta o desenho"));
        assert!(!saved.warn_before_closing() && !selected().warn_before_closing());
        assert_eq!(saved.notice(), None);
    }

    #[test]
    fn closing_without_drawings_does_not_ask() {
        let mut session = selected();

        assert_eq!(click(&mut session, Button::Close), Reaction::Finish(Ending::Cancel));
        assert_eq!(session.notice(), None);
    }

    #[test]
    fn escape_puts_the_tool_of_a_pin_down_then_goes_back_to_it_and_so_does_the_cross_with_no_warning() {
        let mut session = editing(actual_size());
        session.draw_on_a_pin();
        session.key(Key::R, NO_MODIFIERS);
        drag(&mut session, point(300, 200), point(380, 260));

        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Pin));
        assert_eq!(session.close(), Reaction::Finish(Ending::Pin));
        assert!(session.notice().is_none());
    }

    fn type_text(session: &mut CaptureSession, text: &str) {
        for unit in text.encode_utf16() {
            session.type_unit(unit);
        }
    }

    #[test]
    fn a_double_click_edits_a_kept_text_again_and_one_undo_brings_the_old_text_back() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        let typed = shape_bounds(&session);
        session.press(point(505, 205), NO_MODIFIERS);
        session.release();
        session.double_press(point(505, 205), NO_MODIFIERS);
        session.release();

        assert!(session.chrome().is_some_and(|chrome| chrome.typing.is_some()));
        assert_eq!(session.shapes().count(), 1);

        type_text(&mut session, "!");
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!(shape_bounds(&session), vec![Rect { right: typed[0].right + 11, ..typed[0] }]);

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), typed);
    }

    fn writing(text: &str) -> CaptureSession {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, text);

        session
    }

    fn open_words(session: &CaptureSession) -> &str {
        session.typing.text().unwrap().content()
    }

    #[test]
    fn a_press_inside_the_open_text_puts_the_caret_there_and_one_away_from_it_ends_the_text() {
        let mut session = writing("Confrir");
        assert_eq!(session.cursor_at(point(540, 210), NO_MODIFIERS), Cursor::TextBeam);

        session.press(point(544, 210), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "e");
        assert_eq!(open_words(&session), "Conferir");

        session.press(point(500, 400), NO_MODIFIERS);
        session.release();
        assert_eq!((session.typing.is_typing(), session.layers.shapes().len()), (false, 1));
    }

    #[test]
    fn a_double_click_marks_a_word_and_typing_or_pasting_takes_its_place() {
        let mut session = writing("ver sexta");
        session.double_press(point(560, 210), NO_MODIFIERS);
        session.release();
        assert_eq!(session.marked_words(), Some("sexta"));
        assert_eq!(session.chrome().unwrap().typing.map(|typing| typing.caret), Some(None));

        type_text(&mut session, "a");
        assert_eq!((open_words(&session), session.marked_words()), ("ver a", None));

        session.key(Key::A, CONTROL);
        assert!(session.takes_a_paste());

        session.paste("colado");
        assert_eq!(open_words(&session), "colado");
    }

    #[test]
    fn a_third_click_marks_the_whole_text_and_away_from_it_is_a_plain_press() {
        let mut session = writing("ver sexta");
        session.double_press(point(560, 210), NO_MODIFIERS);
        session.release();
        session.triple_press(point(560, 210), NO_MODIFIERS);
        session.release();
        assert_eq!(session.marked_words(), Some("ver sexta"));

        session.triple_press(point(500, 400), NO_MODIFIERS);
        session.release();
        assert_eq!((session.typing.is_typing(), session.layers.shapes().len()), (false, 1));
    }

    #[test]
    fn arrows_with_control_walk_through_the_words_and_leave_the_area_alone() {
        let mut session = writing("um dois");
        session.key(Key::Left, CONTROL);
        type_text(&mut session, "x");
        session.key(Key::Up, CONTROL);
        type_text(&mut session, "y");

        assert_eq!(open_words(&session), "yum xdois");
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn undo_takes_back_the_last_word_and_the_drawing_before_once_the_text_is_empty() {
        for undo in [None, Some(Button::Undo)] {
            let mut session = with_line();
            click(&mut session, TEXT);
            session.press(point(500, 400), NO_MODIFIERS);
            session.release();
            type_text(&mut session, "um dois");

            let back = |session: &mut CaptureSession| match undo {
                Some(button) => click(session, button),
                None => session.key(Key::Z, CONTROL),
            };

            back(&mut session);
            assert_eq!(open_words(&session), "um");
            assert!(session.toolbar().is_enabled(Button::Redo));

            session.key(Key::Y, CONTROL);
            assert_eq!(open_words(&session), "um dois");

            back(&mut session);
            back(&mut session);
            assert_eq!((open_words(&session), session.layers.shapes().len()), ("", 1));

            back(&mut session);
            assert!(!session.typing.is_typing() && session.layers.shapes().is_empty());
        }
    }

    #[test]
    fn a_long_text_goes_down_before_the_edge_of_the_area() {
        let mut session = writing(&"palavra ".repeat(12));
        let frame = session.chrome().unwrap().typing.unwrap().frame;
        session.key(Key::Escape, NO_MODIFIERS);

        assert!((AREA.right - 100..AREA.right).contains(&frame.right), "{frame:?}");
    }

    #[test]
    fn the_dashed_edge_moves_the_open_text_and_the_grip_changes_its_width() {
        let mut session = writing("um dois tres");
        let before = session.chrome().unwrap().typing.unwrap();
        let grip = before.grip.center();
        assert_eq!(session.cursor_at(grip, NO_MODIFIERS), Cursor::ResizeHorizontal);
        assert_eq!(session.cursor_at(point(540, before.frame.top), NO_MODIFIERS), Cursor::Move);

        session.take_dirty();
        drag(&mut session, grip, point(grip.x - 40, grip.y));
        let narrow = session.typing.text().unwrap().bounds();
        assert!(narrow.right < before.frame.right - 30);

        drag(&mut session, point(540, before.frame.top), point(560, before.frame.top + 50));
        assert_eq!(session.typing.text().unwrap().bounds(), narrow.translated(point(20, 50)));
        assert_eq!(session.selection(), Some(AREA));

        type_text(&mut session, "!");
        assert_eq!(open_words(&session), "um dois tres!");
    }

    #[test]
    fn a_text_only_opened_moved_and_put_back_makes_no_step() {
        let mut session = with_a_text_open_again(None);
        let frame = session.chrome().unwrap().typing.unwrap().frame;
        let edge = point(frame.left + 5, frame.top);
        drag(&mut session, edge, point(edge.x + 30, edge.y));
        drag(&mut session, point(edge.x + 30, edge.y), edge);
        session.key(Key::Escape, NO_MODIFIERS);
        session.key(Key::Z, CONTROL);

        assert!(session.layers.shapes().is_empty());
    }

    #[test]
    fn a_double_click_on_a_kept_text_puts_the_caret_where_it_was_made() {
        let mut session = with_a_text_open_again(None);
        type_text(&mut session, "!");

        assert_eq!(open_words(&session), "!hi");
    }

    #[test]
    fn a_blink_repaints_only_the_caret() {
        let mut session = writing("um dois");
        session.take_dirty();
        let beat = session.caret_beat();
        let caret = session.chrome().unwrap().typing.unwrap().caret.unwrap();
        session.blink_caret();

        assert_eq!(session.take_dirty(), [caret]);
        assert_eq!(session.chrome().unwrap().typing.unwrap().caret, None);
        assert_eq!(session.caret_beat(), beat);
        assert_eq!(caret.width(), 2);
    }

    #[test]
    fn the_background_and_the_outline_take_the_place_of_each_other() {
        let mut session = writing("hi");
        let backing = |session: &CaptureSession| session.typing.text().unwrap().backing();

        for (button, wanted) in
            [(Backing::Plate, Backing::Plate), (Backing::Outline, Backing::Outline), (Backing::Outline, Backing::Bare)]
        {
            click(&mut session, Button::Backing(button));
            assert_eq!((backing(&session), open_words(&session)), (wanted, "hi"));
        }
    }

    fn with_a_text_open_again(tool: Option<Key>) -> CaptureSession {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        session.key(tool.unwrap_or(Key::Escape), NO_MODIFIERS);
        session.double_press(point(505, 205), NO_MODIFIERS);
        session.release();

        session
    }

    fn kept_text(session: &mut CaptureSession) -> Text {
        session.key(Key::Escape, NO_MODIFIERS);

        session.layers.shapes()[0].editable_text().unwrap()
    }

    #[test]
    fn a_color_a_size_and_a_background_chosen_while_typing_change_the_text_and_keep_it_open() {
        for tool in [None, Some(Key::P)] {
            let mut session = with_a_text_open_again(tool);
            let before = session.typing.text().cloned().unwrap();

            for button in [Button::Color(3), Button::Size(2), Button::Backing(Backing::Plate)] {
                click(&mut session, button);

                assert!(session.typing.is_typing() && is_active(&session, button), "{button:?}");
            }

            let area = session.selection();
            let text = kept_text(&mut session);

            assert_eq!(area, Some(AREA));
            assert_eq!((text.content(), text.font().color, text.backing()), ("hi", PALETTE[3], Backing::Plate));
            assert!(text.font().height > before.font().height);
            assert_eq!(session.layers.shapes().len(), 1);
        }
    }

    #[test]
    fn the_color_shown_while_typing_is_the_one_of_the_text() {
        let mut session = with_a_text_open_again(None);
        click(&mut session, Button::Color(3));
        session.key(Key::Escape, NO_MODIFIERS);
        click(&mut session, TEXT);
        session.press(point(700, 300), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "red");
        click(&mut session, Button::Color(0));
        session.key(Key::Escape, NO_MODIFIERS);
        session.double_press(point(505, 205), NO_MODIFIERS);

        assert!(is_active(&session, Button::Color(3)));
    }

    #[test]
    fn the_copied_color_is_the_screens_as_the_loupe_shows_it_without_drawings() {
        assert!(!Ending::CopyColor.shows_drawings());
        assert!(
            [Ending::Copy, Ending::Save, Ending::Pin, Ending::CopyText, Ending::Cancel]
                .iter()
                .all(|ending| ending.shows_drawings())
        );
    }

    fn backings(session: &CaptureSession) -> Vec<Backing> {
        session.layers.shapes().iter().filter_map(|layer| layer.editable_text()).map(|text| text.backing()).collect()
    }

    #[test]
    fn a_background_chosen_for_the_text_tool_goes_under_the_next_texts() {
        let mut session = selected();
        click(&mut session, TEXT);
        assert!(!is_active(&session, Button::Backing(Backing::Plate)));

        click(&mut session, Button::Backing(Backing::Plate));
        session.press(point(500, 200), NO_MODIFIERS);
        type_text(&mut session, "oi");
        session.finish_editing();

        assert!(is_active(&session, Button::Backing(Backing::Plate)));
        assert_eq!(backings(&session), [Backing::Plate]);
        assert_eq!(session.choices().style_of(Tool::Text).backing, Backing::Plate);
    }

    #[test]
    fn a_picked_text_gains_and_loses_its_background_and_one_undo_brings_it_back() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        type_text(&mut session, "oi");
        session.finish_editing();
        session.press(point(505, 205), NO_MODIFIERS);
        session.release();
        click(&mut session, Button::Backing(Backing::Plate));

        assert!(is_active(&session, Button::Backing(Backing::Plate)));
        assert_eq!(backings(&session), [Backing::Plate]);

        session.key(Key::Z, CONTROL);
        assert_eq!(backings(&session), [Backing::Bare]);

        session.key(Key::Y, CONTROL);
        session.press(point(505, 205), NO_MODIFIERS);
        session.release();
        click(&mut session, Button::Backing(Backing::Plate));
        assert_eq!(backings(&session), [Backing::Bare]);
    }

    #[test]
    fn reopening_a_text_and_leaving_it_unchanged_adds_no_undo_step() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        session.press(point(505, 205), NO_MODIFIERS);
        session.release();
        session.double_press(point(505, 205), NO_MODIFIERS);
        session.release();
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!(session.shapes().count(), 1);

        session.key(Key::Z, CONTROL);

        assert!(session.layers.shapes().is_empty());
    }

    #[test]
    fn reopening_a_text_to_change_only_its_background_keeps_the_change() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        type_text(&mut session, "hi");
        session.finish_editing();
        let bare = session.layers.shapes()[0].editable_text().unwrap();
        let plated = bare.clone().on(Backing::Plate);

        assert!(bare.is_same(&bare.clone()));
        assert!(!bare.is_same(&plated));
    }

    #[test]
    fn a_size_brings_a_text_stretched_by_its_corner_back_to_that_size() {
        let mut session = selected();
        click(&mut session, TEXT);
        click(&mut session, Button::Size(0));
        drag(&mut session, point(900, 450), point(900, 450));
        session.key(Key::Escape, NO_MODIFIERS);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        let typed = shape_bounds(&session);
        drag(&mut session, point(505, 205), point(505, 205));
        let corner = outlines(&session).0.map(|frame| point(frame.right, frame.bottom)).unwrap_or_default();
        drag(&mut session, corner, point(corner.x + 300, corner.y + 300));

        assert!(shape_bounds(&session)[0].height() > 5 * typed[0].height());

        click(&mut session, Button::Size(0));

        assert_eq!(shape_bounds(&session), typed);
    }

    #[test]
    fn the_wheel_leaves_the_tools_thickness_alone_when_no_shape_is_picked() {
        let mut session = selected();
        click(&mut session, LINE);
        session.wheel(100);
        drag(&mut session, point(500, 200), point(700, 200));

        assert!(is_active(&session, Button::Size(1)));
        assert_eq!(shape_bounds(&session), vec![Rect::spanning(point(500, 200), point(700, 200)).inflated(4)]);
    }

    #[test]
    fn a_size_sets_the_thickness_of_the_next_shapes_and_of_the_picked_one_in_one_undo_step() {
        let mut session = with_line();
        let drawn = shape_bounds(&session);
        drag(&mut session, point(600, 200), point(600, 200));
        click(&mut session, Button::Size(2));

        assert!(is_active(&session, Button::Size(2)));
        assert_eq!(shape_bounds(&session), vec![drawn[0].inflated(2)]);

        session.key(Key::Z, CONTROL);
        drag(&mut session, point(500, 350), point(700, 350));

        assert_eq!(
            shape_bounds(&session),
            vec![drawn[0], Rect::spanning(point(500, 350), point(700, 350)).inflated(6)]
        );
    }

    const SMALL_WINDOW: Rect = Rect { left: 500, top: 300, right: 700, bottom: 400 };
    const BIG_WINDOW: Rect = Rect { left: 100, top: 100, right: 1500, bottom: 900 };

    fn with_windows() -> CaptureSession {
        let mut session = fresh();
        session.keep_windows([SMALL_WINDOW, BIG_WINDOW, Rect { left: -300, top: 0, right: 50, bottom: 80 }]);

        session
    }

    #[test]
    fn with_nothing_selected_the_topmost_window_under_the_pointer_lights_up() {
        let mut session = with_windows();
        session.move_to(point(600, 350), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));
        assert_eq!(session.chrome().and_then(|chrome| chrome.window_outline), Some(SMALL_WINDOW));

        session.move_to(point(200, 200), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BIG_WINDOW));

        session.move_to(point(10, 10), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(Rect { left: 0, top: 0, right: 50, bottom: 80 }));

        session.move_to(point(1800, 1000), NO_MODIFIERS);

        assert_eq!(session.lit_area(), None);
        assert!(session.chrome().is_none());
    }

    #[test]
    fn a_click_selects_the_window_under_it_and_a_drag_still_draws_an_area() {
        let mut session = with_windows();
        session.move_to(point(600, 350), NO_MODIFIERS);
        session.press(point(600, 350), NO_MODIFIERS);
        session.move_to(point(602, 351), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(SMALL_WINDOW));

        session.move_to(point(200, 200), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        let mut session = with_windows();
        drag(&mut session, point(200, 200), point(400, 450));

        assert_eq!(session.selection(), Some(Rect::spanning(point(200, 200), point(400, 450))));
        assert_eq!(session.lit_area(), session.selection());
    }

    const SCREEN_OFFSET: Point = Point { x: 100, y: 50 };
    const BUTTON_ON_SCREEN: Rect = Rect { left: 640, top: 370, right: 700, bottom: 400 };
    const BUTTON: Rect = Rect { left: 540, top: 320, right: 600, bottom: 350 };

    #[derive(Default)]
    struct OneButton {
        answer: Cell<Option<FoundElement>>,
        is_due: Cell<bool>,
        answers_at_once: bool,
    }

    impl ElementFinder for OneButton {
        fn start(&self, _screen: &[u32], _area: Rect) {}

        fn look_for(&self, at: Point, window: Rect) {
            let is_on_button = window == SMALL_WINDOW.translated(SCREEN_OFFSET) && BUTTON_ON_SCREEN.contains(at);
            let elements = is_on_button.then_some(Element::plain(BUTTON_ON_SCREEN)).into_iter().collect();
            self.answer.set(Some(FoundElement { at, window, elements }));
            self.is_due.set(self.answers_at_once);
        }

        fn found(&self) -> Option<FoundElement> {
            self.is_due.replace(true).then(|| self.answer.take()).flatten()
        }

        fn touching(&self, _area: Rect) -> Vec<Rect> {
            vec![BUTTON_ON_SCREEN]
        }
    }

    fn with_one_button() -> CaptureSession {
        let mut session = with_windows();
        session.find_elements_with(Rc::new(OneButton::default()), SCREEN_OFFSET);

        session
    }

    const PANEL_ON_SCREEN: Rect = Rect { left: 610, top: 360, right: 720, bottom: 440 };
    const PANEL: Rect = Rect { left: 510, top: 310, right: 620, bottom: 390 };

    #[derive(Default)]
    struct NestedButton {
        answer: RefCell<Option<FoundElement>>,
    }

    impl ElementFinder for NestedButton {
        fn start(&self, _screen: &[u32], _area: Rect) {}

        fn look_for(&self, at: Point, window: Rect) {
            let elements = [BUTTON_ON_SCREEN, PANEL_ON_SCREEN].into_iter().filter(|element| element.contains(at));
            let elements = elements.map(Element::plain).collect();
            *self.answer.borrow_mut() = Some(FoundElement { at, window, elements });
        }

        fn found(&self) -> Option<FoundElement> {
            self.answer.borrow_mut().take()
        }

        fn touching(&self, _area: Rect) -> Vec<Rect> {
            vec![BUTTON_ON_SCREEN, PANEL_ON_SCREEN]
        }
    }

    fn with_a_nested_button() -> CaptureSession {
        let mut session = with_windows();
        session.find_elements_with(Rc::new(NestedButton::default()), SCREEN_OFFSET);

        session
    }

    fn drag_holding(session: &mut CaptureSession, from: Point, to: Point, modifiers: Modifiers) {
        session.press(from, modifiers);
        session.move_to(to, modifiers);
        session.release();
    }

    #[test]
    fn an_area_drawn_with_control_close_to_an_element_lands_on_its_edges() {
        let mut session = with_one_button();
        drag_holding(&mut session, point(537, 323), point(603, 347), CONTROL);

        assert_eq!(session.selection(), Some(BUTTON));
    }

    #[test]
    fn a_side_dragged_with_control_close_to_a_window_edge_lands_on_it_and_the_other_sides_stay() {
        let mut session = with_one_button();
        drag(&mut session, point(300, 320), point(450, 380));
        drag_holding(&mut session, point(450, 350), point(503, 350), CONTROL);

        assert_eq!(session.selection(), Some(Rect { left: 300, top: 320, right: 500, bottom: 380 }));
    }

    #[test]
    fn control_let_go_in_the_middle_of_a_drag_frees_the_area_again() {
        let mut session = with_one_button();
        session.press(point(537, 323), NO_MODIFIERS);
        session.move_to(point(603, 347), CONTROL);

        assert_eq!(session.selection(), Some(BUTTON));

        session.move_to(point(603, 347), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(Rect::spanning(point(537, 323), point(603, 347))));
    }

    #[test]
    fn without_control_or_with_shift_too_the_area_follows_the_pointer_exactly() {
        let free = Some(Rect::spanning(point(537, 323), point(603, 347)));

        for modifiers in [NO_MODIFIERS, CONTROL_SHIFT] {
            let mut session = with_one_button();
            drag_holding(&mut session, point(537, 323), point(603, 347), modifiers);

            assert_eq!(session.selection(), free);
        }
    }

    #[test]
    fn with_no_element_search_control_leaves_the_area_where_the_pointer_is() {
        let mut session = with_windows();
        drag_holding(&mut session, point(497, 303), point(650, 350), CONTROL);

        assert_eq!(session.selection(), Some(Rect::spanning(point(497, 303), point(650, 350))));
    }

    fn measured_words(session: &CaptureSession) -> Vec<String> {
        let drawn: Vec<Drawn> = session.measures.iter().flat_map(|measures| drawing_of(measures)).collect();

        let words = drawn.into_iter().filter_map(|drawn| match drawn {
            Drawn::CenteredText(_, words, _) => Some(words),
            _ => None,
        });

        words.collect()
    }

    #[test]
    fn alt_measures_the_lit_element_up_to_its_neighbors_and_releasing_it_goes_back_to_capturing() {
        let mut session = with_a_nested_button();
        move_and_receive(&mut session, BUTTON.center());
        session.take_dirty();
        session.start_measuring();
        let changed = session.take_dirty();

        assert_eq!(measured_words(&session), ["30", "20", "10", "40", "60 × 30"]);
        assert!(changed.iter().any(|area| area.union(BUTTON) == *area));
        assert!(session.chrome().unwrap().label.is_none() && session.loupe().is_none());

        session.stop_measuring();
        session.take_dirty();

        assert!(session.measures().next().is_none());
        assert!(session.chrome().unwrap().label.is_some() && session.loupe().is_some());
    }

    #[test]
    fn with_an_area_chosen_a_click_keeps_the_measures_as_a_drawing() {
        let mut session = with_a_nested_button();
        drag(&mut session, point(PANEL.left - 5, PANEL.top - 5), point(PANEL.right + 5, PANEL.bottom + 5));
        session.start_measuring();
        session.move_to(BUTTON.center(), NO_MODIFIERS);
        session.take_dirty();

        assert_eq!(measured_words(&session), ["30", "20", "10", "40", "60 × 30"]);
        assert_eq!(session.chrome().unwrap().measured_outline, Some(BUTTON));

        session.press(BUTTON.center(), NO_MODIFIERS);
        session.release();
        session.stop_measuring();
        session.take_dirty();
        let kept: Vec<Tool> = session.shapes().map(Shape::tool).collect();
        session.key(Key::Z, CONTROL);

        assert_eq!(kept, [Tool::Measure]);
        assert_eq!(session.shapes().count(), 0);
    }

    #[test]
    fn without_elements_alt_measures_nothing() {
        let mut session = with_windows();
        session.move_to(BUTTON.center(), NO_MODIFIERS);
        session.start_measuring();
        session.take_dirty();

        assert!(session.measures().next().is_none());
    }

    #[test]
    fn the_wheel_climbs_from_the_element_to_the_ones_around_it_and_back() {
        let mut session = with_a_nested_button();
        session.move_to(point(550, 330), NO_MODIFIERS);

        let mut lit_after = |steps: i32| {
            session.wheel(steps);
            session.lit_area()
        };

        assert_eq!(lit_after(1), Some(PANEL));
        assert_eq!(lit_after(1), Some(SMALL_WINDOW));
        assert_eq!(lit_after(5), Some(SMALL_WINDOW));
        assert_eq!(lit_after(-1), Some(PANEL));
        assert_eq!(lit_after(-9), Some(BUTTON));
    }

    #[test]
    fn the_level_holds_on_the_same_element_and_starts_again_on_another() {
        let mut session = with_a_nested_button();
        session.move_to(point(550, 330), NO_MODIFIERS);
        session.wheel(1);
        session.move_to(point(560, 335), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(PANEL));

        session.move_to(point(680, 380), NO_MODIFIERS);
        session.move_to(point(550, 330), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));
    }

    #[test]
    fn a_click_takes_the_level_the_wheel_lit() {
        let mut session = with_a_nested_button();
        session.move_to(point(550, 330), NO_MODIFIERS);
        session.wheel(1);
        session.press(point(550, 330), NO_MODIFIERS);
        session.release();

        assert_eq!(session.chosen_area(), Some(PANEL));
    }

    fn move_and_receive(session: &mut CaptureSession, at: Point) {
        session.move_to(at, NO_MODIFIERS);
        session.receive_element();
    }

    #[test]
    fn an_element_known_at_once_lights_up_with_the_move_itself() {
        let mut session = with_windows();
        let finder = OneButton { answers_at_once: true, ..OneButton::default() };
        session.find_elements_with(Rc::new(finder), SCREEN_OFFSET);
        session.move_to(point(550, 330), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));
        assert!(!session.is_looking_for_element());
    }

    #[test]
    fn the_element_under_the_pointer_lights_up_once_its_answer_arrives() {
        let mut session = with_one_button();
        session.move_to(point(550, 330), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));
        assert!(session.is_looking_for_element());

        session.receive_element();

        assert_eq!(session.lit_area(), Some(BUTTON));
        assert!(!session.is_looking_for_element());
    }

    #[test]
    fn the_element_stays_lit_while_the_pointer_is_on_it_and_its_window_lights_once_it_leaves() {
        let mut session = with_one_button();
        move_and_receive(&mut session, point(550, 330));
        session.move_to(point(560, 340), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));

        session.move_to(point(650, 380), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        session.receive_element();

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        session.move_to(point(200, 200), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BIG_WINDOW));
    }

    #[test]
    fn an_element_found_before_lights_at_once_when_the_pointer_comes_back() {
        let mut session = with_one_button();
        move_and_receive(&mut session, point(550, 330));
        session.move_to(point(650, 380), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        session.move_to(point(545, 325), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));
    }

    #[test]
    fn a_click_on_an_element_selects_just_that_element() {
        let mut session = with_one_button();
        move_and_receive(&mut session, point(550, 330));
        session.press(point(550, 330), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(BUTTON));
    }

    fn window_outline(session: &CaptureSession) -> Option<Rect> {
        session.chrome().and_then(|chrome| chrome.window_outline)
    }

    #[test]
    fn with_an_area_selected_a_dashed_outline_marks_the_window_a_click_outside_would_take() {
        let mut session = with_windows();
        drag(&mut session, AREA.origin(), point(AREA.right, AREA.bottom));
        session.move_to(point(1200, 700), NO_MODIFIERS);

        assert_eq!(window_outline(&session), Some(BIG_WINDOW));
        assert_eq!(session.lit_area(), Some(AREA));

        session.move_to(point(600, 350), NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);

        session.move_to(point(1200, 700), NO_MODIFIERS);
        session.press(point(1200, 700), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(BIG_WINDOW));
    }

    #[test]
    fn once_a_press_becomes_a_drag_the_lit_window_goes_dark_and_stays_unmarked() {
        let mut session = with_windows();
        session.press(point(600, 350), NO_MODIFIERS);
        session.move_to(point(606, 356), NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);
        assert!(session.take_dirty().iter().any(|area| area.intersection(SMALL_WINDOW) == Some(SMALL_WINDOW)));

        session.move_to(point(1200, 700), NO_MODIFIERS);
        session.release();

        assert_eq!(window_outline(&session), None);
        assert_eq!(session.lit_area(), Some(Rect { left: 600, top: 350, right: 1200, bottom: 700 }));
    }

    #[test]
    fn with_a_tool_on_or_over_the_toolbar_no_window_is_outlined() {
        let mut session = with_windows();
        drag(&mut session, AREA.origin(), point(AREA.right, AREA.bottom));
        let panel = bar_of(&session).panel;
        let between_buttons = point(panel.left + 1, panel.top + panel.height() / 2);
        session.move_to(between_buttons, NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);

        session.press(between_buttons, NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(AREA));

        click(&mut session, LINE);
        session.move_to(point(1200, 700), NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);
    }

    #[test]
    fn the_loupe_follows_the_pointer_while_an_area_is_picked_and_leaves_once_it_is_chosen() {
        let mut session = fresh();

        assert_eq!(session.loupe(), None);

        session.move_to(point(300, 200), NO_MODIFIERS);
        let first = session.loupe().map(|loupe| loupe.panel).unwrap();

        assert!(session.take_dirty().contains(&first));

        session.move_to(point(310, 200), NO_MODIFIERS);
        let second = session.loupe().map(|loupe| loupe.panel).unwrap();

        assert!(session.take_dirty().starts_with(&[first, second]));

        session.press(point(310, 200), NO_MODIFIERS);
        session.move_to(point(600, 500), NO_MODIFIERS);

        assert_eq!(session.loupe().map(|loupe| loupe.pixel), Some(point(600, 500)));

        session.release();

        assert_eq!(session.loupe(), None);
    }

    #[test]
    fn c_copies_the_color_under_the_loupe_and_is_ignored_once_an_area_is_chosen() {
        let mut session = fresh();
        session.move_to(point(300, 200), NO_MODIFIERS);

        assert_eq!(session.key(Key::C, NO_MODIFIERS), Reaction::Finish(Ending::CopyColor));
        assert_eq!(
            session.exported_area(Ending::CopyColor),
            Some(Rect { left: 300, top: 200, right: 301, bottom: 201 })
        );

        let mut session = selected();

        assert_eq!(session.key(Key::C, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.exported_area(Ending::Copy), Some(AREA));
    }

    #[test]
    fn with_the_loupe_turned_off_nothing_follows_the_pointer_and_c_does_nothing() {
        let mut session = fresh();
        session.turn_off_loupe();
        session.move_to(point(300, 200), NO_MODIFIERS);

        assert_eq!(session.loupe(), None);
        assert_eq!(session.key(Key::C, NO_MODIFIERS), Reaction::Continue);
    }

    #[test]
    fn stepping_back_clears_the_area_keeps_the_drawings_and_closes_only_with_nothing_selected() {
        let mut session = selected();
        session.keep_recent_areas(vec![AREA]);
        click(&mut session, PEN);
        drag(&mut session, point(500, 200), point(600, 300));
        session.step_back();

        assert_eq!(session.step_back(), Reaction::Continue);
        assert_eq!(session.selection(), None);
        assert!(session.loupe().is_some());

        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
        assert_eq!(session.shapes().count(), 1);

        session.step_back();

        assert_eq!(session.step_back(), Reaction::Continue);
        assert_eq!(notice_text(&session), Some(ONE_DISCARDED));
        assert_eq!(session.step_back(), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn stepping_back_lets_go_of_the_text_the_picked_drawing_and_the_tool_before_the_area() {
        let mut session = selected();
        click(&mut session, TEXT);
        drag(&mut session, point(500, 200), point(500, 200));
        session.type_unit(u16::from(b'a'));

        assert_eq!(session.step_back(), Reaction::Continue);
        assert_eq!((session.typing.is_typing(), session.shapes().count()), (false, 1));
        assert!(session.tool.is_some());

        session.step_back();
        let drawn = session.shapes().next().unwrap().bounds().center();
        drag(&mut session, drawn, drawn);

        assert_eq!((session.tool, session.picking.picked().is_some()), (None, true));
        assert_eq!(session.step_back(), Reaction::Continue);
        assert_eq!((session.picking.picked().is_some(), session.shapes().count()), (false, 1));
        assert_eq!(session.selection(), Some(AREA));

        session.step_back();

        assert_eq!(session.selection(), None);
    }

    #[test]
    fn stepping_back_while_the_left_button_drags_does_nothing() {
        let mut session = fresh();
        session.press(point(300, 200), NO_MODIFIERS);
        session.move_to(point(600, 500), NO_MODIFIERS);

        assert_eq!(session.step_back(), Reaction::Continue);
        assert!(session.selection().is_some());
    }

    #[test]
    fn the_right_button_and_escape_leave_a_drawing_being_moved_alone() {
        for let_go in [CaptureSession::step_back, |session: &mut CaptureSession| session.key(Key::Escape, NO_MODIFIERS)]
        {
            let mut session = page_with_paper(Key::R);
            drag(&mut session, point(200, 200), point(320, 260));
            let drawn = session.shapes().next().unwrap().bounds();
            session.press(point(200, 230), NO_MODIFIERS);
            session.move_to(point(240, 230), NO_MODIFIERS);

            assert_eq!(let_go(&mut session), Reaction::Continue);

            session.release();

            assert_eq!(session.shapes().next().unwrap().bounds(), drawn.translated(point(40, 0)));
        }
    }

    const OLDER: Rect = Rect { left: 100, top: 100, right: 300, bottom: 250 };
    const OLDEST: Rect = Rect { left: 1200, top: 600, right: 1500, bottom: 900 };
    const OFF_SCREEN: Rect = Rect { left: -500, top: 0, right: -10, bottom: 100 };

    fn with_recent_areas(areas: &[Rect]) -> CaptureSession {
        let mut session = fresh();
        session.keep_recent_areas(areas.to_vec());

        session
    }

    #[test]
    fn u_brings_back_the_last_area_and_does_nothing_without_one() {
        let mut session = fresh();
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), None);

        session.keep_recent_areas(vec![AREA]);
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn u_goes_back_through_the_recent_areas_and_shift_u_comes_forward() {
        let mut session = with_recent_areas(&[AREA, OLDER, OLDEST]);
        let mut press = |modifiers| {
            session.key(Key::U, modifiers);
            session.selection()
        };

        let backwards = [press(NO_MODIFIERS), press(NO_MODIFIERS), press(NO_MODIFIERS), press(NO_MODIFIERS)];
        let forwards = [press(SHIFT), press(SHIFT), press(SHIFT)];

        assert_eq!(backwards, [Some(AREA), Some(OLDER), Some(OLDEST), Some(OLDEST)]);
        assert_eq!(forwards, [Some(OLDER), Some(AREA), Some(AREA)]);
    }

    #[test]
    fn an_area_off_the_screen_is_skipped_and_kept_out_of_the_selection() {
        let mut session = with_recent_areas(&[OFF_SCREEN, AREA, OFF_SCREEN, OLDER]);
        session.key(Key::U, NO_MODIFIERS);
        let first = session.selection();
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(first, Some(AREA));
        assert_eq!(session.selection(), Some(OLDER));

        let mut alone = with_recent_areas(&[OFF_SCREEN]);
        alone.key(Key::U, NO_MODIFIERS);

        assert_eq!(alone.selection(), None);
    }

    #[test]
    fn changing_the_area_by_hand_starts_again_from_the_newest() {
        let mut session = with_recent_areas(&[AREA, OLDER]);
        session.key(Key::U, NO_MODIFIERS);
        session.key(Key::U, NO_MODIFIERS);
        drag(&mut session, point(1300, 700), point(1600, 900));
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn the_size_label_shows_which_recent_area_is_on() {
        let mut session = with_recent_areas(&[AREA, OLDER, OLDEST]);
        session.key(Key::U, NO_MODIFIERS);
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(label_text(&session), "200 × 150 · 2/3");

        session.press(point(OLDER.right, OLDER.bottom), NO_MODIFIERS);
        session.move_to(point(OLDER.right + 10, OLDER.bottom), NO_MODIFIERS);
        session.release();

        assert_eq!(label_text(&session), "210 × 150");
    }

    #[test]
    fn starting_on_the_newest_area_lets_u_go_on_to_the_one_before() {
        let mut session = with_recent_areas(&[OFF_SCREEN, AREA, OLDER]);
        session.select_newest_area();
        let started_on = session.selection();
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(started_on, Some(AREA));
        assert_eq!(session.selection(), Some(OLDER));
    }

    #[test]
    fn a_last_area_off_the_screen_keeps_the_current_selection() {
        let mut session = selected();
        session.keep_recent_areas(vec![OFF_SCREEN]);
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn a_letter_picks_its_tool_but_not_while_typing() {
        let mut session = selected();
        session.key(Key::A, NO_MODIFIERS);

        assert!(is_active(&session, Button::Tool(Tool::Stroke(Stroke::Arrow))));
        assert_eq!(label_text(&session), "600 × 400");

        session.key(Key::A, NO_MODIFIERS);

        assert!(!is_active(&session, Button::Tool(Tool::Stroke(Stroke::Arrow))));

        session.key(Key::T, NO_MODIFIERS);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        session.key(Key::P, NO_MODIFIERS);

        assert!(is_active(&session, TEXT));
        assert_eq!(session.key(Key::P, CONTROL), Reaction::Continue);
        assert!(is_active(&session, TEXT));
    }

    #[test]
    fn the_sizes_and_the_tool_in_hand_show_its_color_and_effects_show_none() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::Color(3));
        let color_of = |session: &CaptureSession, button: Button| {
            bar_of(session).items.iter().find(|item| item.button == button).and_then(|item| item.color)
        };

        assert_eq!(color_of(&session, Button::Size(1)), Some(PALETTE[3]));
        assert_eq!(color_of(&session, PEN), Some(PALETTE[3]));
        assert_eq!(color_of(&session, TEXT), Some(PALETTE[0]));

        session.key(Key::X, NO_MODIFIERS);

        assert_eq!(color_of(&session, Button::Size(1)), None);
        assert_eq!(color_of(&session, Button::Tool(Tool::Stroke(Stroke::Pixelate))), None);
    }

    #[test]
    fn the_tool_stays_on_so_shapes_can_be_drawn_one_after_another() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Arrow)));
        drag(&mut session, point(500, 200), point(700, 300));
        drag(&mut session, point(500, 350), point(700, 450));

        assert_eq!(session.selection(), Some(AREA));
        assert_eq!(session.shapes().count(), 2);
        assert!(is_active(&session, Button::Tool(Tool::Stroke(Stroke::Arrow))));
    }

    #[test]
    fn with_a_tool_on_the_pointer_over_a_shape_shows_it_can_be_moved() {
        let session = with_line();

        assert_eq!(session.cursor_at(point(600, 201), NO_MODIFIERS), Cursor::Move);
        assert_eq!(session.cursor_at(point(600, 300), NO_MODIFIERS), Cursor::Crosshair);
    }

    #[test]
    fn choosing_the_active_tool_again_turns_it_off() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, PEN);

        assert_eq!(label_text(&session), "600 × 400");
    }

    #[test]
    fn keys_and_buttons_finish_the_session() {
        let mut session = selected();

        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::Copy));
        assert_eq!(session.key(Key::S, CONTROL), Reaction::Finish(Ending::Save));
        assert_eq!(click(&mut session, Button::Save), Reaction::Finish(Ending::Save));
        assert_eq!(click(&mut session, Button::Pin), Reaction::Finish(Ending::Pin));
        assert_eq!(session.key(Key::F, NO_MODIFIERS), Reaction::Finish(Ending::Pin));
        assert_eq!(click(&mut session, Button::Close), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn the_scroll_button_hands_over_the_selection() {
        let mut session = selected();

        assert_eq!(click(&mut session, Button::Scroll), Reaction::Finish(Ending::Scroll));
        assert_eq!(session.exported_area(Ending::Scroll), session.selection());
    }

    #[test]
    fn the_scroll_button_is_off_while_there_are_drawings_and_its_tip_says_why() {
        let mut session = with_line();

        assert!(!session.toolbar().is_enabled(Button::Scroll));
        assert_eq!(click(&mut session, Button::Scroll), Reaction::Continue);

        session.move_to(center_of(&session, Button::Scroll), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session).map(|tip| tip.text), Some(PORTUGUESE.scroll_blocked.into()));

        session.key(Key::Z, CONTROL);

        assert_eq!(click(&mut session, Button::Scroll), Reaction::Finish(Ending::Scroll));
    }

    #[test]
    fn the_record_button_and_g_hand_over_the_selection_but_only_before_drawing() {
        let mut session = selected();

        assert_eq!(click(&mut session, Button::Record), Reaction::Finish(Ending::Record));
        assert_eq!(session.key(Key::G, NO_MODIFIERS), Reaction::Finish(Ending::Record));
        assert_eq!(session.exported_area(Ending::Record), session.selection());

        let mut drawn = with_line();
        drawn.move_to(center_of(&drawn, Button::Record), NO_MODIFIERS);
        drawn.show_tip();

        assert!(!drawn.toolbar().is_enabled(Button::Record));
        assert_eq!(drawn.key(Key::G, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(tip(&drawn).map(|tip| tip.text), Some(PORTUGUESE.record_blocked.into()));
    }

    #[test]
    fn asked_to_record_before_an_area_it_hands_over_the_first_one_picked() {
        let mut session = fresh();
        session.record_when_picked();
        session.press(point(100, 100), NO_MODIFIERS);
        session.move_to(point(400, 300), NO_MODIFIERS);

        assert_eq!(session.release(), Reaction::Finish(Ending::Record));
        assert_eq!(session.exported_area(Ending::Record), session.selection());
    }

    #[test]
    fn a_click_on_nothing_picks_no_area_to_record() {
        let mut session = fresh();
        session.record_when_picked();
        session.press(point(100, 100), NO_MODIFIERS);

        assert_eq!(session.release(), Reaction::Continue);
    }

    #[test]
    fn asked_to_record_with_an_area_picked_it_hands_it_over_unless_there_are_drawings() {
        assert_eq!(selected().record_now_or_when_picked(), Reaction::Finish(Ending::Record));

        let mut drawn = with_line();

        assert_eq!(drawn.record_now_or_when_picked(), Reaction::Continue);
        assert!(!drawn.records_when_picked);
    }

    #[test]
    fn g_records_nothing_on_a_pin() {
        let mut session = selected();
        session.draw_on_a_pin();

        assert_eq!(session.key(Key::G, NO_MODIFIERS), Reaction::Continue);
    }

    #[test]
    fn g_records_nothing_on_a_long_capture() {
        let mut session = long_page();
        session.draw_on_a_page();

        assert_eq!(session.key(Key::G, NO_MODIFIERS), Reaction::Continue);
    }

    #[test]
    fn canceling_hands_over_nothing() {
        assert_eq!(selected().exported_area(Ending::Cancel), None);
    }

    #[test]
    fn drawings_kept_from_an_earlier_edit_come_back_and_undo_stops_at_them() {
        let mut first = selected();
        click(&mut first, LINE);
        drag(&mut first, point(450, 150), point(650, 150));
        let kept = first.finished_drawings();
        let mut again = selected();
        again.draw_on_the_picture(kept.clone());

        assert_eq!(shape_bounds(&again), shape_bounds(&first));
        assert!(!again.toolbar().is_enabled(Button::Undo));

        again.key(Key::Z, CONTROL);

        assert_eq!(again.finished_drawings().shapes.len(), 1);
    }

    #[test]
    fn the_drawings_over_the_area_are_counted_from_its_corner() {
        let session = with_line();
        let drawings = session.drawings_over(AREA);
        let expected = shape_bounds(&session).into_iter().map(|bounds| bounds.translated(AREA.origin().opposite()));

        assert_eq!(
            drawings.shapes.iter().map(|shape| shape.bounds()).collect::<Vec<_>>(),
            expected.collect::<Vec<_>>()
        );
        assert!(drawings.grows);
    }

    #[test]
    fn a_drawing_cut_by_the_area_keeps_the_paper_as_it_was_and_one_away_from_it_is_left_out() {
        let session = with_line();
        let cut = session.drawings_over(Rect { right: 600, ..AREA });
        let away = session.drawings_over(Rect { left: 800, ..AREA });

        assert_eq!((cut.shapes.len(), cut.grows), (1, false));
        assert!(away.shapes.is_empty());
    }

    #[test]
    fn a_number_out_of_the_area_is_kept_so_the_others_do_not_change() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Badge));
        drag(&mut session, point(450, 200), point(450, 200));
        drag(&mut session, point(900, 200), point(900, 200));
        let drawings = session.drawings_over(Rect { left: 800, ..AREA });

        assert_eq!(drawings.shapes.iter().map(|shape| shape.number()).collect::<Vec<_>>(), [Some(1), Some(2)]);
    }

    fn dressed() -> CaptureSession {
        let mut session = long_page();
        session.draw_on_a_page();
        session.key(Key::D, NO_MODIFIERS);

        session
    }

    fn part_of_backdrops(session: &CaptureSession, part: BackdropPart) -> Point {
        let area = session.backdrop_area().unwrap();
        let spots = (area.top..area.bottom).flat_map(|y| (area.left..area.right).map(move |x| point(x, y)));
        let look = session.backdrop_look();
        let found: Vec<Point> = spots.filter(|at| look.part_at(area, session.backdrop(), *at) == Some(part)).collect();
        let (first, last) = (found[0], found[found.len() - 1]);

        point((first.x + last.x) / 2, (first.y + last.y) / 2)
    }

    fn press_part(session: &mut CaptureSession, part: BackdropPart) {
        let at = part_of_backdrops(session, part);
        drag(session, at, at);
    }

    #[test]
    fn an_area_capture_has_neither_the_strip_nor_the_joining() {
        let mut session = selected();
        session.key(Key::K, NO_MODIFIERS);
        session.key(Key::J, NO_MODIFIERS);
        session.paste_a_capture();

        assert!(!session.is_cutting() && !session.is_joining());
        assert_eq!(session.take_wanted_capture(), None);
    }

    #[test]
    fn the_background_key_dresses_a_long_capture_and_a_pin_but_never_an_area() {
        let mut area = selected();
        let mut pin = long_page();
        pin.draw_on_a_pin();
        area.key(Key::D, NO_MODIFIERS);
        pin.key(Key::D, NO_MODIFIERS);

        assert_eq!((area.backdrop(), area.side_room()), (None, Size::default()));
        assert_eq!([pin.backdrop(), dressed().backdrop()], [Some(Backdrop::default()); 2]);
        assert_eq!(pin.backdrop_chrome().unwrap().panel.size().width, pin.side_room().width);
    }

    #[test]
    fn a_dressed_capture_is_copied_with_its_background_and_read_without_it() {
        let session = dressed();
        let page = session.selection().unwrap();
        let canvas = Backdrop::default().canvas(page);

        assert_eq!(session.exported_area(Ending::Copy), Some(canvas));
        assert_eq!(session.exported_area(Ending::Save), Some(canvas));
        assert_eq!(session.exported_area(Ending::CopyText), Some(page));
        assert!(canvas.width() > page.width() && canvas.height() > page.height());
    }

    #[test]
    fn dragging_a_slider_of_the_background_is_one_undo_step() {
        let mut session = dressed();
        let start = part_of_backdrops(&session, BackdropPart::Dial(Dial::Corner));
        session.press(start, NO_MODIFIERS);
        (1..20).for_each(|step| session.move_to(point(start.x + step, start.y), NO_MODIFIERS));
        session.release();
        let rounder = session.backdrop().unwrap().corner;
        session.key(Key::Z, CONTROL);
        let before = session.backdrop().unwrap().corner;
        session.key(Key::Z, CONTROL);

        assert!(rounder > before);
        assert_eq!((before, session.backdrop()), (Backdrop::default().corner, None));
    }

    #[test]
    fn escape_leaves_the_color_code_then_the_panel_and_keeps_the_background() {
        let mut session = dressed();
        press_part(&mut session, BackdropPart::Swatch(OWN));
        press_part(&mut session, BackdropPart::Color(ColorPart::Code));
        let was_writing = session.is_writing_a_color();
        session.key(Key::Escape, NO_MODIFIERS);
        let (is_writing, is_open) = (session.is_writing_a_color(), session.backdrop_chrome().is_some());
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!((was_writing, is_writing, is_open), (true, false, true));
        assert_eq!((session.backdrop_chrome(), session.side_room()), (None, Size::default()));
        assert!(session.backdrop().is_some_and(|backdrop| backdrop.is_own()));
    }

    #[test]
    fn a_color_of_the_capture_paints_the_background_and_the_first_ones_come_back() {
        let mut session = dressed();
        press_part(&mut session, BackdropPart::Swatch(OWN));
        press_part(&mut session, BackdropPart::Color(ColorPart::Pick));
        drag(&mut session, point(500, 400), point(500, 400));
        let is_wanted = session.take_wanted_pixel().is_some();
        session.receive_pixel(PALETTE[3]);
        let picked = session.backdrop().unwrap().own_ends[0];
        press_part(&mut session, BackdropPart::Reset);

        assert!(is_wanted);
        assert_eq!(picked, PALETTE[3]);
        assert_eq!(session.backdrop().unwrap().own_ends, Backdrop::default().own_ends);
    }

    fn tip_over_the_panel(session: &mut CaptureSession, at: Point) -> Option<Label> {
        session.move_to(at, NO_MODIFIERS);
        session.show_tip();

        tip(session)
    }

    #[test]
    fn the_buttons_with_no_words_of_the_background_panel_have_a_tip_under_them() {
        let mut session = dressed();
        press_part(&mut session, BackdropPart::Swatch(OWN));
        press_part(&mut session, BackdropPart::Format(1));
        let buttons = [BackdropPart::Turn, BackdropPart::Color(ColorPart::Pick), BackdropPart::Reset];
        let names = [PORTUGUESE.backdrop_turn, PORTUGUESE.color_from_capture, PORTUGUESE.backdrop_resets[1]];

        for (button, name) in buttons.into_iter().zip(names) {
            let at = part_of_backdrops(&session, button);
            let shown = tip_over_the_panel(&mut session, at).unwrap();

            assert_eq!(shown.text, name);
            assert!(shown.area.top > at.y && !shown.area.contains(at));
        }

        let slider = part_of_backdrops(&session, BackdropPart::Dial(Dial::Shadow));

        assert_eq!(tip_over_the_panel(&mut session, slider), None);

        session.move_to(part_of_backdrops(&session, BackdropPart::Reset), NO_MODIFIERS);

        assert_eq!(tip(&session), None);
    }

    #[test]
    fn a_press_or_a_pointer_gone_takes_the_tip_of_a_panel_away() {
        let mut session = dressed();
        press_part(&mut session, BackdropPart::Format(1));
        let reset = part_of_backdrops(&session, BackdropPart::Reset);
        let shown = tip_over_the_panel(&mut session, reset).map(|tip| tip.area);
        session.take_dirty();
        session.press(reset, NO_MODIFIERS);
        let pressed = (tip(&session), session.take_dirty());
        session.release();
        tip_over_the_panel(&mut session, reset);
        session.lose_pointer();

        assert_eq!((pressed.0, tip(&session)), (None, None));
        assert!(shown.is_some_and(|area| pressed.1.contains(&area)));
    }

    #[test]
    fn a_key_that_closes_a_panel_takes_its_tip_from_the_screen() {
        let mut session = dressed();
        press_part(&mut session, BackdropPart::Format(1));
        let reset = part_of_backdrops(&session, BackdropPart::Reset);
        let shown = tip_over_the_panel(&mut session, reset).map(|tip| tip.area);
        session.take_dirty();
        session.key(Key::D, NO_MODIFIERS);

        assert_eq!((session.backdrop_chrome().is_some(), tip(&session)), (false, None));
        assert!(shown.is_some_and(|area| session.take_dirty().contains(&area)));
    }

    #[test]
    fn the_wheel_over_a_slider_of_the_background_changes_it_by_one() {
        let mut session = dressed();
        let first = Backdrop::default();
        let slider = part_of_backdrops(&session, BackdropPart::Dial(Dial::Margin));
        let was_taking = session.takes_the_wheel();
        session.move_to(slider, NO_MODIFIERS);
        let is_taking = session.takes_the_wheel();
        [1, 1, -1, 1].into_iter().for_each(|steps| session.wheel(steps));
        let wheeled = session.backdrop();
        session.key(Key::Z, CONTROL);

        assert_eq!((was_taking, is_taking), (false, true));
        assert_eq!(wheeled, Some(Backdrop { margin: first.margin + 2, ..first }));
        assert_eq!(session.backdrop(), Some(first));
    }

    #[test]
    fn the_last_background_is_offered_again_after_it_was_taken_away() {
        let mut session = dressed();
        press_part(&mut session, BackdropPart::Swatch(5));
        press_part(&mut session, BackdropPart::Nothing);
        let is_bare = session.backdrop().is_none();
        session.key(Key::D, NO_MODIFIERS);
        session.key(Key::D, NO_MODIFIERS);

        assert!(is_bare);
        assert_eq!(session.backdrop().map(|backdrop| backdrop.swatch()), Some(5));
        assert_eq!(session.choices().backdrop().swatch(), 5);
    }

    #[test]
    fn a_drawing_wholly_on_the_background_is_kept_with_the_capture() {
        let mut session = dressed();
        let page = session.selection().unwrap();
        session.key(Key::L, NO_MODIFIERS);
        let beside = [point(-60, 100), point(-60, 300)].map(|at| session.viewport().point_on_window(at));
        drag(&mut session, beside[0], beside[1]);
        let kept = session.drawings_over(page);

        assert_eq!((kept.shapes.len(), kept.backdrop.is_some()), (1, true));
        assert!(kept.shapes[0].bounds().right < 0);
    }

    #[test]
    fn a_picture_whose_drawings_were_cut_never_grows_its_paper() {
        let page = long_page().bounds;
        let mut session = long_page();
        let line = with_line().finished_drawings().shapes;
        session.draw_on_the_picture(Drawings { shapes: line, grows: false, ..Drawings::default() });
        session.key(Key::L, NO_MODIFIERS);
        drag(&mut session, point(300, 300), point(900, 300));

        assert_eq!(session.exported_area(Ending::Save), Some(page));
        assert!(!session.finished_drawings().grows);
    }

    #[test]
    fn the_finished_drawings_include_the_text_still_being_typed() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");

        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.finished_drawings().shapes.len(), 1);
    }

    #[test]
    fn the_toolbar_and_label_stay_in_the_part_of_a_tall_selection_in_view() {
        let page = Rect { left: 0, top: 0, right: 960, bottom: 2600 };
        let window = Rect { left: 0, top: 0, right: 1440, bottom: 900 };
        let mut session = fresh_on(page);
        session.look_through(Viewport::new(page.size(), window, Scale::from_dpi(96)).scrolled(-8));
        session.preselect(page);
        let chrome = session.chrome().unwrap();
        let is_in_view = |area: Rect| area.intersection(window) == Some(area);

        assert!(chrome.toolbar.is_some_and(|toolbar| is_in_view(toolbar.panel)));
        assert!(chrome.label.as_ref().is_some_and(|label| is_in_view(label.area)));
        assert_eq!(chrome.label.map(|label| label.text).as_deref(), Some("960 × 2600"));
    }

    const SHORT_PICTURE: Rect = Rect { left: 0, top: 0, right: 960, bottom: 600 };
    const EDITOR_WINDOW: Rect = Rect { left: 0, top: 0, right: 1440, bottom: 900 };

    fn editing(viewport: Viewport) -> CaptureSession {
        let mut session = fresh_on(SHORT_PICTURE);
        session.look_through(viewport);
        session.preselect(SHORT_PICTURE);

        session
    }

    fn actual_size() -> Viewport {
        Viewport::of_a_pin(SHORT_PICTURE.size(), EDITOR_WINDOW, Scale::from_dpi(96))
    }

    #[test]
    fn the_tools_of_a_pin_stand_in_a_column_beside_the_room_where_nothing_is_drawn() {
        let stage = Rect { left: 56, top: 32, right: 1056, bottom: 688 };
        let framed = Viewport::of_a_pin(SHORT_PICTURE.size(), stage, Scale::from_dpi(96)).framed_on(stage);
        let mut session = editing(framed);
        session.draw_on_a_pin();
        let bar = bar_of(&session);
        drag(&mut session, point(20, 500), point(40, 400));
        let picture = Rect { left: 76, top: 60, right: 1036, bottom: 660 };

        assert_eq!((bar.panel, bar.look), (Rect { left: 0, top: 32, right: 56, bottom: 688 }, BarLook::Column));
        assert!(!toolbar_buttons(&session).contains(&Button::Pin));
        assert_eq!(session.shapes().count(), 0);
        assert_eq!(session.chrome().and_then(|chrome| chrome.grips), Some(picture));
    }

    #[test]
    fn the_tools_of_a_long_capture_stand_in_a_column_beside_the_room_and_stay_there_while_it_scrolls() {
        let page = Rect { left: 0, top: 0, right: 960, bottom: 6000 };
        let stage = Rect { left: 56, top: 32, right: 1344, bottom: 900 };
        let mut session = fresh_on(page);
        session.look_through(Viewport::of_a_page(page.size(), stage, Scale::from_dpi(96)));
        session.draw_on_a_page();
        session.preselect(page);
        let panel = bar_of(&session).panel;

        assert_eq!(panel, Rect { left: 0, top: 32, right: 56, bottom: 900 });
        assert_eq!(bar_of(&session).look, BarLook::Column);

        session.look_through(Viewport::of_a_page(page.size(), stage, Scale::from_dpi(96)).scrolled(-20));

        assert_eq!(bar_of(&session).panel, panel);
    }

    #[test]
    fn a_long_capture_keeps_its_size_in_the_title_and_labels_only_a_smaller_area() {
        let mut session = editing(actual_size());
        session.draw_on_a_page();

        assert_eq!(session.chrome().and_then(|chrome| chrome.label), None);

        session.key(Key::Escape, NO_MODIFIERS);
        session.preselect(Rect { right: 400, ..SHORT_PICTURE });

        assert_eq!(label_text(&session), "400 × 600");
    }

    fn long_page() -> CaptureSession {
        let page = Rect { left: 0, top: 0, right: 820, bottom: 2960 };
        let stage = Rect { left: 0, top: 32, right: 1000, bottom: 900 };
        let mut session = fresh_on(page);
        session.look_through(Viewport::of_a_page(page.size(), stage, Scale::from_dpi(96)));
        session.preselect(page);

        session
    }

    fn page_with_paper(tool: Key) -> CaptureSession {
        let mut session = long_page();
        session.draw_on_the_picture(Drawings::default());
        session.key(tool, NO_MODIFIERS);

        session
    }

    #[test]
    fn a_whole_page_with_room_around_it_shows_its_grips_with_no_outline_and_crops_from_them() {
        let mut session = page_with_paper(Key::L);
        let page = session.selection().unwrap();
        let chrome = session.chrome().unwrap();
        let grips = chrome.grips.unwrap();
        drag(&mut session, point(grips.right, grips.top + 200), point(grips.right - 300, grips.top + 200));

        assert_eq!((chrome.outlined, grips.size()), (None, page.size()));
        assert_eq!(session.selection(), Some(Rect { right: page.right - 300, ..page }));
    }

    #[test]
    fn a_drawing_around_the_page_joins_it_when_copied_until_it_is_undone() {
        let mut session = page_with_paper(Key::L);
        let page = session.selection().unwrap();
        drag(&mut session, point(20, 300), point(300, 300));
        let painted = session.take_dirty().into_iter().reduce(Rect::union).unwrap();
        let taken = session.exported_area(Ending::Copy).unwrap();

        assert!(taken.left < -70 && Rect { left: 0, ..taken } == page, "{taken:?}");
        assert_eq!((session.exported_area(Ending::Pin), session.lit_area()), (Some(taken), Some(taken)));
        assert_eq!(session.viewport().paper(), taken);
        assert!(painted.contains(point(6, 600)), "{painted:?}");
        assert_eq!(session.selection(), Some(page));

        session.key(Key::Z, Modifiers { is_control: true, is_shift: false });
        session.take_dirty();

        assert_eq!((session.exported_area(Ending::Copy), session.viewport().paper()), (Some(page), page));
    }

    #[test]
    fn a_pointer_that_leaves_the_window_draws_only_up_to_its_edge() {
        let mut session = page_with_paper(Key::L);
        drag(&mut session, point(300, 300), point(-5000, 300));

        assert!(session.exported_area(Ending::Copy).unwrap().left > -150);
    }

    #[test]
    fn a_drawing_is_picked_and_moved_around_the_page() {
        let mut session = page_with_paper(Key::R);
        drag(&mut session, point(200, 200), point(260, 240));
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(200, 220), point(50, 220));

        assert!(session.shapes().next().unwrap().bounds().left < -30);
        assert_eq!(session.cursor_at(point(50, 220), NO_MODIFIERS), Cursor::Move);
    }

    #[test]
    fn only_the_whole_page_is_drawn_around() {
        let mut session = page_with_paper(Key::L);
        let smaller = Rect { left: 100, top: 100, right: 500, bottom: 500 };
        drag(&mut session, point(20, 300), point(300, 300));
        session.preselect(smaller);
        drag(&mut session, point(20, 400), point(300, 400));

        assert_eq!((session.shapes().count(), session.exported_area(Ending::Copy)), (1, Some(smaller)));
    }

    #[test]
    fn an_area_drawn_from_the_margin_of_a_page_stays_inside_the_page() {
        let mut session = long_page();
        drag(&mut session, point(400, 38), point(600, 300));
        let from_above = session.selection();
        session.step_back();
        drag(&mut session, point(5, 300), point(300, 400));

        assert_eq!(from_above, Some(Rect { left: 310, top: 0, right: 510, bottom: 240 }));
        assert_eq!(session.selection(), Some(Rect { left: 0, top: 240, right: 210, bottom: 340 }));
    }

    #[test]
    fn no_color_is_copied_with_the_pointer_off_the_page() {
        let mut session = long_page();
        session.step_back();
        session.move_to(point(400, 300), NO_MODIFIERS);
        let on_the_page = session.exported_area(Ending::CopyColor);
        session.move_to(point(400, 38), NO_MODIFIERS);

        assert_eq!(on_the_page, Some(Rect { left: 310, top: 240, right: 311, bottom: 241 }));
        assert_eq!(session.exported_area(Ending::CopyColor), None);
        assert_eq!(session.key(Key::C, NO_MODIFIERS), Reaction::Continue);
    }

    #[test]
    fn a_pin_being_drawn_on_shows_its_grips_with_no_size_label_and_starts_with_no_tool_in_hand() {
        let arrow = Tool::Stroke(Stroke::Arrow);
        let mut session = editing(actual_size());
        session.keep_choices(LastChoices::default().using(arrow));
        session.draw_on_a_pin();
        let chrome = session.chrome().unwrap();

        assert_eq!((chrome.grips.is_some(), chrome.label.is_some()), (true, false));
        assert_eq!(session.tool, None);
    }

    #[test]
    fn a_pin_being_drawn_on_is_cropped_from_its_edges_moved_from_inside_with_no_tool_and_kept_by_right_clicks() {
        let mut session = editing(actual_size());
        session.draw_on_a_pin();
        let shown = session.chrome().and_then(|chrome| chrome.grips).unwrap();
        drag(&mut session, shown.origin(), point(shown.left + 80, shown.top + 40));
        session.key(Key::R, NO_MODIFIERS);
        drag(&mut session, point(shown.left + 200, shown.top + 200), point(shown.left + 300, shown.top + 260));
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(shown.left + 400, shown.top + 100), point(shown.left + 340, shown.top + 80));
        session.step_back();
        let moved = Rect { left: 20, top: 20, right: 900, bottom: 580 };

        assert_eq!(session.shapes().count(), 1);
        assert_eq!((session.selection(), session.exported_area(Ending::Copy)), (Some(moved), Some(moved)));
        assert!(session.drag.is_none());
    }

    #[test]
    fn enter_takes_a_pin_being_drawn_on_back_to_the_pin_with_its_crop() {
        let mut session = editing(actual_size());
        session.draw_on_a_pin();
        session.key(Key::Left, SHIFT);

        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::Pin));
        assert_eq!(session.exported_area(Ending::Pin), Some(Rect { right: SHORT_PICTURE.right - 1, ..SHORT_PICTURE }));
    }

    #[test]
    fn a_zoomed_picture_keeps_its_toolbar_at_screen_size_and_draws_on_the_pixel_under_the_pointer() {
        let toolbar = bar_of(&editing(actual_size())).panel;
        let twice = actual_size().zoomed(4, point(0, 0));
        let mut session = editing(twice);
        let chrome = session.chrome().unwrap();

        assert_eq!(twice.zoom(), 2 * ACTUAL_SIZE);
        assert_eq!(bar_of(&session).panel.size(), toolbar.size());
        assert_eq!(chrome.outlined, Some(Rect { left: 0, top: 0, right: 1920, bottom: 1200 }));

        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Line)));
        session.take_dirty();
        drag(&mut session, point(241, 141), point(441, 341));
        let ends = session.shapes().find_map(|shape| shape.ends());
        let shown = twice.area_on_window(shape_bounds(&session)[0]);
        let painted = session.take_dirty().into_iter().reduce(Rect::union).unwrap();

        assert_eq!(ends, Some(vec![point(120, 70), point(220, 170)]));
        assert_eq!(painted.intersection(shown), Some(shown));
    }

    #[test]
    fn a_corner_grip_reaches_about_as_far_on_the_screen_at_four_times_the_size() {
        let page = Viewport::of_a_page(SHORT_PICTURE.size(), EDITOR_WINDOW, Scale::from_dpi(96));
        let session = editing(page.zoomed(4, point(0, 0)));

        assert_ne!(session.cursor_at(point(15, 23), NO_MODIFIERS), Cursor::Crosshair);
        assert_eq!(session.cursor_at(point(0, 2), NO_MODIFIERS), Cursor::Crosshair);
    }

    #[test]
    fn a_picture_taller_than_the_window_keeps_its_toolbar_inside_the_bottom_of_the_view() {
        for dpi in [96, 120, 144, 168] {
            toolbar_stays_inside_the_bottom_of_the_view(Scale::from_dpi(dpi));
        }
    }

    fn toolbar_stays_inside_the_bottom_of_the_view(scale: Scale) {
        let page = Rect { left: 0, top: 0, right: 1000, bottom: 2600 };
        let under_a_title_bar = Rect { left: 0, top: scale.px(32), right: 1440, bottom: 900 };
        let top = Viewport::new(page.size(), under_a_title_bar, scale);
        let measure = Rc::new(HalfHeightPerCharacter);
        let mut session = CaptureSession::new(page, scale, measure.clone(), ChromeText { measure, texts: &PORTUGUESE });
        session.preselect(page);

        for viewport in [top, top.scrolled(-1), top.scrolled(-100)] {
            session.look_through(viewport);
            let panel = bar_of(&session).panel;
            let shown = viewport.area_on_window(page);

            assert_eq!(panel.intersection(shown), Some(panel), "{scale:?}");
            assert_eq!(panel.bottom, under_a_title_bar.bottom.min(shown.bottom) - scale.px(10), "{scale:?}");
        }
    }

    #[test]
    fn the_wheel_belongs_to_the_session_only_on_a_picked_shape_or_the_text_being_typed() {
        let mut session = with_line();

        assert!(!session.takes_the_wheel());

        drag(&mut session, point(600, 200), point(600, 200));

        assert!(session.takes_the_wheel());

        session.key(Key::Escape, NO_MODIFIERS);
        session.key(Key::T, NO_MODIFIERS);
        session.press(point(500, 400), NO_MODIFIERS);
        session.release();

        assert!(session.takes_the_wheel());
    }

    #[test]
    fn ctrl_shift_c_copies_the_text_and_enter_still_copies_the_image() {
        let mut session = selected();

        assert_eq!(session.key(Key::C, CONTROL_SHIFT), Reaction::Finish(Ending::CopyText));
        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::Copy));
        assert_eq!(session.exported_area(Ending::CopyText), Some(AREA));
    }

    #[test]
    fn hovering_a_button_repaints_only_the_buttons_it_leaves_and_enters() {
        let mut session = selected();
        session.take_dirty();
        session.move_to(center_of(&session, PEN), NO_MODIFIERS);
        let entered = session.take_dirty();
        session.move_to(center_of(&session, TEXT), NO_MODIFIERS);

        assert_eq!(entered, vec![area_of(&session, PEN)]);
        assert_eq!(session.take_dirty(), vec![area_of(&session, PEN), area_of(&session, TEXT)]);
    }

    #[test]
    fn the_tip_names_the_hovered_button_until_the_pointer_leaves_it() {
        let mut session = selected();
        session.move_to(center_of(&session, Button::Undo), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session).map(|tip| tip.text), Some("Desfazer (Ctrl+Z)".into()));

        let shown = tip(&session).map(|tip| tip.area);
        session.take_dirty();
        session.move_to(point(10, 10), NO_MODIFIERS);

        assert_eq!(tip(&session), None);
        assert!(session.take_dirty().contains(&shown.unwrap_or_default()));
    }

    #[test]
    fn hovering_record_tells_what_it_does_and_its_key() {
        let mut session = selected();
        session.move_to(center_of(&session, Button::Record), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session).map(|tip| tip.text), Some("Gravar a tela (G)".into()));
    }

    #[test]
    fn a_pointer_gone_from_the_window_leaves_no_button_lit_and_no_tip() {
        let mut session = selected();
        session.move_to(center_of(&session, PEN), NO_MODIFIERS);
        session.show_tip();
        session.lose_pointer();

        assert_eq!(tip(&session), None);
        assert!(bar_of(&session).items.iter().all(|item| !item.is_hovered));
        assert!(session.take_dirty().contains(&area_of(&session, PEN)));
    }

    #[test]
    fn a_stroke_dragged_out_of_the_window_goes_on_until_the_button_is_released() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Line)));
        session.press(point(500, 200), NO_MODIFIERS);
        session.move_to(point(600, 200), NO_MODIFIERS);
        session.lose_pointer();
        session.move_to(point(700, 200), NO_MODIFIERS);
        session.release();

        assert_eq!(shape_bounds(&session), shape_bounds(&with_line()));
    }

    #[test]
    fn a_done_report_takes_the_place_of_the_warning_until_it_is_hidden_or_the_warning_comes_back() {
        let mut session = with_line();
        session.close();
        let warning = session.notice().map(|notice| notice.area).unwrap_or_default();
        session.take_dirty();
        session.report_done("Copiada".into());
        let report = session.report().map(|report| report.area).unwrap_or_default();

        assert_eq!((session.notice(), report.top), (None, warning.top));
        assert!(session.take_dirty().iter().any(|area| area.union(report) == *area));
        assert_eq!(session.close(), Reaction::Continue);
        assert!(session.notice().is_some() && session.report().is_none());

        session.report_done("Copiada".into());
        session.hide_report();

        assert!(session.report().is_none());
    }

    #[test]
    fn drawings_just_saved_close_with_no_warning_and_a_new_one_brings_it_back() {
        let mut session = with_line();
        session.keep_as_saved();

        assert_eq!(session.close(), Reaction::Finish(Ending::Cancel));

        drag(&mut session, point(500, 300), point(700, 300));

        assert_eq!(session.close(), Reaction::Continue);
        assert!(session.notice().is_some());
    }

    #[test]
    fn a_window_that_changes_size_takes_its_toolbar_along_and_drops_the_warning() {
        let mut session = with_line();
        session.key(Key::Escape, NO_MODIFIERS);
        session.close();
        let smaller = Rect { left: 0, top: 0, right: 700, bottom: 420 };

        assert!(session.notice().is_some());

        session.move_to_stage(Viewport::new(AREA.size(), smaller, Scale::from_dpi(96)));
        let panel = bar_of(&session).panel;

        assert!(session.notice().is_none());
        assert_eq!(panel.intersection(smaller), Some(panel));
    }

    #[test]
    fn no_tip_shows_away_from_the_toolbar_or_after_a_press() {
        let mut session = selected();
        session.move_to(point(10, 10), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session), None);

        session.move_to(center_of(&session, PEN), NO_MODIFIERS);
        session.show_tip();
        session.press(center_of(&session, PEN), NO_MODIFIERS);

        assert_eq!(tip(&session), None);
    }

    fn with_line() -> CaptureSession {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Line)));
        drag(&mut session, point(500, 200), point(700, 200));

        session
    }

    fn with_arrow() -> CaptureSession {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Arrow)));
        drag(&mut session, point(500, 200), point(700, 200));

        session
    }

    fn extras_drawn(session: &CaptureSession) -> Vec<Extras> {
        session.shapes().filter_map(|shape| shape.extras()).collect()
    }

    const TWO_HEADS: Button = Button::Extra(Extra::TwoHeads);

    #[test]
    fn the_second_head_lights_up_and_stays_for_the_next_arrows() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Arrow)));
        click(&mut session, TWO_HEADS);
        drag(&mut session, point(500, 200), point(700, 200));

        assert!(is_active(&session, TWO_HEADS));
        assert_eq!(extras_drawn(&session), vec![Extras::NONE.toggled(Extra::TwoHeads)]);
        assert!(session.choices().style_of(Tool::Stroke(Stroke::Arrow)).extras.has(Extra::TwoHeads));
    }

    #[test]
    fn the_second_head_goes_on_a_picked_arrow_and_undo_takes_it_off() {
        let mut session = with_arrow();
        drag(&mut session, point(560, 200), point(560, 200));
        click(&mut session, TWO_HEADS);

        assert_eq!(extras_drawn(&session), vec![Extras::NONE.toggled(Extra::TwoHeads)]);

        session.key(Key::Z, CONTROL);

        assert_eq!(extras_drawn(&session), vec![Extras::NONE]);
    }

    #[test]
    fn a_rectangle_takes_a_fill_and_round_corners_and_the_ellipse_keeps_its_own_choice() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Rectangle)));
        click(&mut session, Button::Extra(Extra::Filled));
        click(&mut session, Button::Extra(Extra::Rounded));
        drag(&mut session, point(500, 200), point(600, 260));
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Ellipse)));
        let ellipse_lit = is_active(&session, Button::Extra(Extra::Filled));
        drag(&mut session, point(500, 300), point(600, 360));
        let filled_and_rounded = Extras::NONE.toggled(Extra::Filled).toggled(Extra::Rounded);

        assert!(!ellipse_lit);
        assert_eq!(extras_drawn(&session), vec![filled_and_rounded, Extras::NONE]);
    }

    #[test]
    fn a_picked_arrow_has_a_handle_in_the_middle_that_bends_it() {
        let mut session = with_arrow();
        drag(&mut session, point(560, 200), point(560, 200));
        let handles = session.chrome().map(|chrome| chrome.picked_handles.len());
        drag(&mut session, point(600, 200), point(600, 140));
        let ends = session.shapes().find_map(|shape| shape.ends());

        assert_eq!(handles, Some(3));
        assert_eq!(ends, Some(vec![point(500, 200), point(700, 200), point(600, 140)]));
    }

    fn shape_bounds(session: &CaptureSession) -> Vec<Rect> {
        session.shapes().map(|shape| shape.bounds()).collect()
    }

    fn colors(session: &CaptureSession) -> Vec<Color> {
        session.shapes().flat_map(colors_of).collect()
    }

    fn with_rectangle() -> CaptureSession {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Rectangle)));
        drag(&mut session, point(500, 200), point(700, 300));

        session
    }

    fn picked_handles(session: &CaptureSession) -> Vec<Rect> {
        session.chrome().map(|chrome| chrome.picked_handles).unwrap_or_default()
    }

    fn outlines(session: &CaptureSession) -> (Option<Rect>, Option<Rect>) {
        let chrome = session.chrome();

        (chrome.as_ref().and_then(|chrome| chrome.picked_outline), chrome.and_then(|chrome| chrome.hovered_outline))
    }

    #[test]
    fn with_control_held_a_tool_draws_over_a_kept_shape_instead_of_grabbing_it() {
        let mut session = with_line();
        let drawn = shape_bounds(&session);
        session.move_to(point(600, 201), CONTROL);

        assert_eq!(outlines(&session), (None, None));
        assert_eq!(session.cursor_at(point(600, 201), CONTROL), Cursor::Crosshair);

        session.press(point(600, 201), CONTROL);
        session.move_to(point(650, 300), CONTROL);
        session.release();

        assert_eq!(session.shapes().count(), 2);
        assert_eq!(shape_bounds(&session)[0], drawn[0]);
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn a_control_double_click_on_a_kept_text_starts_a_new_one_over_it() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        session.press(point(505, 205), CONTROL);
        session.release();
        session.double_press(point(505, 205), CONTROL);
        session.release();
        type_text(&mut session, "!");
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!(session.shapes().count(), 2);
    }

    const EVERY_STROKE: [Tool; 10] = [
        Tool::Stroke(Stroke::Pen),
        Tool::Stroke(Stroke::Marker),
        Tool::Stroke(Stroke::Line),
        Tool::Stroke(Stroke::Arrow),
        Tool::Stroke(Stroke::Rectangle),
        Tool::Stroke(Stroke::Ellipse),
        Tool::Stroke(Stroke::Pixelate),
        Tool::Stroke(Stroke::Blur),
        Tool::Stroke(Stroke::Spotlight),
        Tool::Stroke(Stroke::Magnifier),
    ];
    const EMPTY_PLACE: Point = Point { x: 500, y: 300 };

    fn with_a_tool_that_lets_go_first(tool: Tool) -> CaptureSession {
        let mut session = with_line();
        session.lets_go_first = [&EVERY_STROKE[..], &[Tool::Text, Tool::Badge]].concat().leak();
        session.tool = Some(tool);

        session
    }

    fn click_with(session: &mut CaptureSession, at: Point, modifiers: Modifiers) {
        session.press(at, modifiers);
        session.move_to(at, modifiers);
        session.release();
    }

    #[test]
    fn a_marker_left_out_of_the_list_leaves_its_dot_with_a_click() {
        let mut session = with_line();
        session.lets_go_first = &[Tool::Text];
        session.choose_tool(Tool::Stroke(Stroke::Marker));
        click_with(&mut session, EMPTY_PLACE, NO_MODIFIERS);

        assert_eq!(session.shapes().count(), 2);
    }

    #[test]
    fn any_stroke_put_in_the_list_is_born_from_a_drag_and_not_from_a_click() {
        for tool in EVERY_STROKE {
            let mut session = with_a_tool_that_lets_go_first(tool);
            drag(&mut session, EMPTY_PLACE, EMPTY_PLACE.translated(point(CLICK_SLOP, CLICK_SLOP)));
            assert_eq!(session.shapes().count(), 1, "{tool:?}");

            drag(&mut session, EMPTY_PLACE, EMPTY_PLACE.translated(point(CLICK_SLOP + 1, CLICK_SLOP + 1)));
            assert_eq!(session.shapes().count(), 2, "{tool:?}");
        }
    }

    #[test]
    fn a_text_or_a_number_that_lets_go_first_is_placed_by_the_next_click_or_at_once_with_control() {
        for tool in [Tool::Text, Tool::Badge] {
            let picked = || {
                let mut session = with_a_tool_that_lets_go_first(tool);
                click_with(&mut session, point(600, 201), NO_MODIFIERS);
                assert!(session.picking.picked().is_some());

                session
            };

            let mut session = picked();
            click_with(&mut session, EMPTY_PLACE, NO_MODIFIERS);
            assert!(session.picking.picked().is_none() && session.shapes().count() == 1, "{tool:?}");

            click_with(&mut session, EMPTY_PLACE, NO_MODIFIERS);
            assert_eq!(session.shapes().count(), 2, "{tool:?}");

            let mut quick = picked();
            click_with(&mut quick, EMPTY_PLACE, CONTROL);
            assert_eq!(quick.shapes().count(), 2, "{tool:?}");
        }
    }

    #[test]
    fn a_control_click_away_from_an_open_text_ends_it_and_starts_another() {
        let mut session = writing("um");
        click_with(&mut session, point(500, 400), CONTROL);

        assert_eq!((open_words(&session), session.layers.shapes().len()), ("", 1));
    }

    #[test]
    fn a_press_on_a_drawn_shape_drags_it_even_with_its_tool_on() {
        let mut session = with_line();
        let drawn = shape_bounds(&session);
        drag(&mut session, point(600, 201), point(650, 301));

        assert_eq!(session.selection(), Some(AREA));
        assert_eq!(shape_bounds(&session), vec![drawn[0].translated(point(50, 100))]);
        assert_eq!(session.key(Key::Z, CONTROL), Reaction::Continue);
        assert_eq!(shape_bounds(&session), drawn);
    }

    #[test]
    fn delete_removes_the_picked_shape_and_escape_lets_go_of_it_and_the_tool_before_closing() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));

        assert!(!picked_handles(&session).is_empty());
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert!(picked_handles(&session).is_empty());

        drag(&mut session, point(600, 200), point(600, 200));
        session.key(Key::Delete, NO_MODIFIERS);

        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn a_shape_is_outlined_while_the_pointer_is_over_it_even_with_a_tool_on() {
        let mut session = with_line();
        session.move_to(point(600, 202), NO_MODIFIERS);

        assert!(outlines(&session).1.is_some());

        session.move_to(point(600, 300), NO_MODIFIERS);

        assert_eq!(outlines(&session), (None, None));
    }

    #[test]
    fn dragging_a_corner_of_the_picked_shape_stretches_it_and_undo_restores_it() {
        let mut session = with_rectangle();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        let corner = outlines(&session).0.map(|frame| point(frame.right, frame.bottom)).unwrap_or_default();
        drag(&mut session, corner, point(corner.x + 100, corner.y + 100));

        assert_eq!(
            shape_bounds(&session),
            vec![Rect {
                right: drawn[0].right + 100,
                bottom: drawn[0].bottom + 100,
                ..drawn[0]
            }]
        );
        assert_eq!(session.selection(), Some(AREA));

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), drawn);
    }

    fn is_active(session: &CaptureSession, button: Button) -> bool {
        session.toolbar().is_active(button)
    }

    #[test]
    fn a_new_size_and_a_recalled_mark_repaint_the_size_label() {
        let mut session = selected();
        let label = |session: &CaptureSession| session.chrome().and_then(|chrome| chrome.label).unwrap().area;
        let is_repainted = |dirty: Vec<Rect>, label: Rect| dirty.iter().any(|area| area.union(label) == *area);
        session.take_dirty();
        drag(&mut session, point(AREA.right, AREA.bottom), point(AREA.right - 20, AREA.bottom - 20));

        assert!(is_repainted(session.take_dirty(), label(&session)));

        session.keep_recent_areas(vec![AREA]);
        session.key(Key::U, NO_MODIFIERS);

        assert!(is_repainted(session.take_dirty(), label(&session)));
    }

    #[test]
    fn resizing_a_large_selection_repaints_only_the_strips_along_its_edges() {
        let mut session = fresh();
        let large = Rect { left: 100, top: 100, right: 1800, bottom: 1000 };
        drag(&mut session, large.origin(), point(large.right, large.bottom));
        session.take_dirty();
        drag(&mut session, point(large.right, large.bottom), point(1790, 990));
        let painted: i32 = session.take_dirty().iter().map(|area| area.width() * area.height()).sum();
        let changed = Rect { left: 1790, top: 990, right: 1800, bottom: 1000 };

        assert!(painted < large.width() * large.height() / 4);
        assert!(session.take_dirty().is_empty());
        assert_eq!(changed_band(large, Rect { right: 1790, bottom: 990, ..large }, 8)[1].top, 982);
        assert!(changed_band(large, changed, 8).contains(&large.inflated(8)));
    }

    #[test]
    fn enter_always_copies_also_after_a_capture_that_was_saved() {
        let mut first = selected();

        assert_eq!(click(&mut first, Button::Save), Reaction::Finish(Ending::Save));

        let mut second = selected();
        second.keep_choices(first.choices());

        assert!(toolbar_buttons(&second).contains(&Button::Copy));
        assert_eq!(second.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::Copy));
        assert_eq!(second.key(Key::C, CONTROL), Reaction::Finish(Ending::Copy));
    }

    pub(super) const ADDRESS: Rect = Rect { left: 40, top: 40, right: 160, bottom: 56 };
    const PHONE: Rect = Rect { left: 40, top: 90, right: 180, bottom: 106 };

    pub(super) fn private_lines() -> Vec<Vec<Word>> {
        let word = |text: &str, area: Rect| Word { text: text.into(), area };

        vec![vec![word("ana@exemplo.com", ADDRESS)], vec![word("51999990000", PHONE)]]
    }

    fn with_private_data() -> CaptureSession {
        let mut session = selected();
        session.key(Key::X, NO_MODIFIERS);
        session.take_dirty();
        click(&mut session, Button::FindData);
        session.area_to_read();
        session.receive_words(&[private_lines()]);
        session.take_dirty();

        session
    }

    pub(super) fn words_on(session: &CaptureSession, button: Button) -> Option<String> {
        let items = bar_of(session).items.into_iter();

        items.filter(|item| item.button == button).find_map(|item| item.text).map(|text| text.words)
    }

    #[test]
    fn the_button_that_says_how_much_it_hides_has_no_tip() {
        let mut session = with_private_data();
        session.move_to(center_of(&session, Button::HideData), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session), None);
    }

    #[test]
    fn hidden_data_is_one_flat_block_with_nothing_left_to_read() {
        let mut session = with_private_data();
        click(&mut session, Button::HideData);

        for shape in session.shapes() {
            let Some(Drawn::Pixelated(area, block)) = drawing_of(shape).pop() else { panic!("not pixelated") };

            assert_eq!(area.blocks(block, SCREEN), [area]);
        }

        assert_eq!(session.shapes().count(), 2);
    }

    #[test]
    fn private_data_is_outlined_and_the_button_hides_all_of_it_as_drawings() {
        let mut session = with_private_data();
        let width = bar_of(&session).panel.width();

        assert_eq!(session.chrome().unwrap().found_outlines.len(), 2);
        assert_eq!(words_on(&session, Button::HideData).as_deref(), Some("Esconder os 2 dados"));
        assert!(bar_of(&session).title.is_none() && width == bar_of(&selected()).panel.width());

        click(&mut session, Button::HideData);
        session.take_dirty();

        assert_eq!(shape_bounds(&session).len(), 2);
        assert_eq!(words_on(&session, Button::HideData), None);
        assert_eq!(words_on(&session, Button::FindData).as_deref(), Some("Procurar dados"));

        session.key(Key::Z, CONTROL);

        assert_eq!(words_on(&session, Button::HideData).as_deref(), Some("Esconder o dado"));
    }

    #[test]
    fn a_click_on_private_data_hides_just_that_one_and_a_drag_pixelates_where_it_was_drawn() {
        let mut session = with_private_data();
        let address = ADDRESS.translated(AREA.origin());
        session.press(address.center(), NO_MODIFIERS);
        session.release();

        assert_eq!(shape_bounds(&session), [address.inflated(2)]);

        drag(&mut session, point(700, 300), point(800, 350));

        assert_eq!(shape_bounds(&session)[1], Rect { left: 700, top: 300, right: 800, bottom: 350 });
    }

    #[test]
    fn the_outlines_leave_with_the_tool_and_come_back_without_reading_again() {
        let mut session = with_private_data();
        session.key(Key::P, NO_MODIFIERS);
        let without_the_tool = session.chrome().unwrap().found_outlines.len();
        let changed = session.take_dirty();
        session.key(Key::X, NO_MODIFIERS);

        assert_eq!(without_the_tool, 0);
        assert!(changed.iter().any(|area| area.contains(ADDRESS.translated(AREA.origin()).center())));
        assert_eq!(session.area_to_read(), None);
        assert_eq!(session.chrome().unwrap().found_outlines.len(), 2);
    }

    fn with_codes(texts: &[&str]) -> CaptureSession {
        let mut session = selected();
        session.show_codes_with(Rc::new(HalfHeightPerCharacter));
        let area = session.area_with_codes().unwrap();
        let place = |index: i32| Rect { left: 20, top: 10, right: 60, bottom: 50 }.translated(point(index * 200, 0));
        let codes = texts.iter().zip(0..).map(|(text, index)| QrCode { text: (*text).into(), area: place(index) });
        session.receive_codes(codes.collect());
        session.take_dirty();

        assert_eq!(area, AREA);

        session
    }

    fn chip_of(session: &CaptureSession) -> Option<CodeChip> {
        session.chrome().unwrap().code_chip
    }

    fn press_on_the_chip(session: &mut CaptureSession, action: CodeAction) -> Reaction {
        let buttons = chip_of(session).unwrap().buttons;
        let button = buttons.iter().find(|button| button.action == action).unwrap();

        session.press(button.label.area.center(), NO_MODIFIERS)
    }

    #[test]
    fn a_code_in_the_area_is_outlined_and_its_link_is_opened_or_copied_only_when_asked() {
        let mut session = with_codes(&[" https://exemplo.com/cardapio "]);

        assert_eq!(session.chrome().unwrap().found_outlines.len(), 1);
        assert_eq!(chip_of(&session).unwrap().name.text, "exemplo.com");
        assert_eq!(press_on_the_chip(&mut session, CodeAction::Open), Reaction::Finish(Ending::OpenLink));
        assert_eq!(session.taken_code(Ending::OpenLink).as_deref(), Some("https://exemplo.com/cardapio"));
        assert_eq!(press_on_the_chip(&mut session, CodeAction::Copy), Reaction::Finish(Ending::CopyCode));
        assert_eq!(session.taken_code(Ending::CopyCode).as_deref(), Some(" https://exemplo.com/cardapio "));
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn a_code_that_is_not_a_link_never_opens() {
        let session = with_codes(&["file:///C:/Windows/notepad.exe"]);

        assert_eq!(chip_of(&session).unwrap().buttons.len(), 1);
        assert_eq!(session.taken_code(Ending::OpenLink), None);
    }

    #[test]
    fn the_chip_leaves_while_drawing_and_while_the_area_changes_and_comes_back_without_reading_again() {
        let mut session = with_codes(&["Mesa 12"]);
        let chip = chip_of(&session).unwrap();
        session.key(Key::P, NO_MODIFIERS);

        assert_eq!((chip_of(&session), session.chrome().unwrap().found_outlines.len()), (None, 0));
        assert!(session.take_dirty().iter().any(|area| area.union(chip.panel) == *area));

        session.key(Key::P, NO_MODIFIERS);

        assert_eq!(chip_of(&session), Some(chip));
        assert_eq!(session.area_with_codes(), None);

        session.key(Key::P, NO_MODIFIERS);
        drag(&mut session, point(500, 300), point(600, 350));
        session.key(Key::P, NO_MODIFIERS);

        assert_eq!(chip_of(&session), None);

        session.key(Key::Z, CONTROL);
        session.press(AREA.corners()[2], NO_MODIFIERS);

        assert_eq!(chip_of(&session), None);

        session.release();

        assert!(chip_of(&session).is_some());
    }

    #[test]
    fn the_chip_follows_the_pointer_from_code_to_code_and_stays_while_it_is_over_the_chip() {
        let mut session = with_codes(&["Mesa 1", "Mesa 2"]);
        let name = |session: &CaptureSession| chip_of(session).unwrap().name.text;
        let second = session.chrome().unwrap().found_outlines[1];

        assert_eq!(name(&session), "Mesa 1");

        session.move_to(second.center(), NO_MODIFIERS);

        assert_eq!(name(&session), "Mesa 2");

        let button = chip_of(&session).unwrap().buttons[0].label.area.center();
        session.move_to(button, NO_MODIFIERS);

        assert_eq!(name(&session), "Mesa 2");
        assert!(chip_of(&session).unwrap().buttons[0].is_hovered);
        assert_eq!(session.cursor_at(button, NO_MODIFIERS), Cursor::Arrow);
    }

    #[test]
    fn a_press_on_the_chip_beside_its_buttons_does_nothing() {
        let mut session = with_codes(&["Mesa 12"]);
        let icon = chip_of(&session).unwrap().icon.center();

        assert_eq!(session.press(icon, NO_MODIFIERS), Reaction::Continue);

        session.move_to(icon.translated(point(50, 50)), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn codes_are_not_looked_for_where_nobody_asked() {
        assert_eq!(selected().area_with_codes(), None);
    }

    #[test]
    fn a_tool_key_puts_its_shape_on_the_face_of_its_group() {
        let mut session = selected();
        session.key(Key::E, NO_MODIFIERS);
        session.key(Key::L, NO_MODIFIERS);

        assert!(toolbar_buttons(&session).contains(&Button::Tool(Tool::Stroke(Stroke::Ellipse))));
        assert!(!toolbar_buttons(&session).contains(&Button::Tool(Tool::Stroke(Stroke::Rectangle))));
        assert!(toolbar_buttons(&session).contains(&LINE));
        assert!(is_active(&session, LINE));
    }

    #[test]
    fn a_picked_blur_turns_into_another_effect_over_the_same_area_and_undo_brings_it_back() {
        let area = Rect { left: 700, top: 300, right: 800, bottom: 350 };
        let pixelate = Button::Variant(Tool::Stroke(Stroke::Pixelate));
        let mut session = selected();
        session.key(Key::B, NO_MODIFIERS);
        drag(&mut session, area.origin(), point(area.right, area.bottom));
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, area.center(), area.center());
        let tools = |session: &CaptureSession| session.shapes().map(|shape| shape.tool()).collect::<Vec<_>>();

        assert!(toolbar_buttons(&session).contains(&pixelate));

        click(&mut session, pixelate);

        assert_eq!(tools(&session), [Tool::Stroke(Stroke::Pixelate)]);
        assert_eq!(shape_bounds(&session), [area]);
        assert!(is_active(&session, pixelate) && session.picking.picked().is_some());

        session.key(Key::Z, CONTROL);

        assert_eq!(tools(&session), [Tool::Stroke(Stroke::Blur)]);
    }

    const LENS: Button = Button::Tool(Tool::Stroke(Stroke::Magnifier));

    fn magnifying(from: Point, to: Point) -> CaptureSession {
        let mut session = selected();
        session.key(Key::Z, NO_MODIFIERS);
        drag(&mut session, from, to);

        session
    }

    fn lens_of(session: &CaptureSession) -> [Rect; 2] {
        let lens = session.shapes().find_map(|shape| match drawing_of(shape)[..] {
            [Drawn::Magnified(lens)] => Some(lens),
            _ => None,
        });

        lens.map(|lens| [lens.detail.area(), lens.glass.area()]).unwrap()
    }

    #[test]
    fn z_takes_the_magnifier_and_control_z_still_undoes() {
        let mut session = magnifying(point(500, 200), point(580, 230));

        assert!(is_active(&session, LENS));
        assert_eq!(lens_of(&session)[0], Rect { left: 500, top: 200, right: 580, bottom: 230 });
        assert_eq!(lens_of(&session)[1].size(), Size { width: 240, height: 90 });

        session.key(Key::Z, CONTROL);

        assert_eq!(session.shapes().count(), 0);
        assert!(is_active(&session, LENS));
    }

    #[test]
    fn the_glass_stays_inside_the_chosen_area_wherever_the_detail_is() {
        for from in [point(410, 110), point(910, 110), point(410, 460), point(915, 465)] {
            let session = magnifying(from, from.translated(point(80, 30)));
            let [detail, glass] = lens_of(&session);

            assert_eq!(glass.intersection(AREA), Some(glass));
            assert_eq!(glass.intersection(detail), None);
        }
    }

    #[test]
    fn dragging_the_glass_leaves_the_detail_and_one_undo_puts_it_back() {
        let mut session = magnifying(point(500, 200), point(580, 230));
        let [detail, glass] = lens_of(&session);
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, glass.center(), glass.center().translated(point(20, 40)));

        assert_eq!(lens_of(&session), [detail, glass.translated(point(20, 40))]);

        drag(&mut session, detail.center(), detail.center().translated(point(-30, 10)));

        assert_eq!(lens_of(&session), [detail.translated(point(-30, 10)), glass.translated(point(20, 40))]);

        session.key(Key::Z, CONTROL);
        session.key(Key::Z, CONTROL);

        assert_eq!(lens_of(&session), [detail, glass]);
    }

    #[test]
    fn a_click_on_a_lens_picks_it_without_changing_it() {
        let mut session = magnifying(point(500, 200), point(580, 230));
        let before = lens_of(&session);
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, before[1].center(), before[1].center());

        assert!(session.picking.picked().is_some());
        assert_eq!(lens_of(&session), before);
        assert!(is_active(&session, Button::Zoom(1)) && is_active(&session, Button::Round(false)));
    }

    #[test]
    fn a_picked_lens_takes_another_zoom_and_shape_and_the_next_one_starts_with_them() {
        let mut session = magnifying(point(500, 200), point(580, 230));
        session.key(Key::Escape, NO_MODIFIERS);
        let middle = lens_of(&session)[1].center();
        drag(&mut session, middle, middle);
        click(&mut session, Button::Zoom(0));

        assert_eq!(lens_of(&session)[1].size(), Size { width: 160, height: 60 });

        click(&mut session, Button::Round(true));

        assert_eq!(lens_of(&session)[1].size(), Size { width: 160, height: 160 });
        assert!(is_active(&session, Button::Zoom(0)) && is_active(&session, Button::Round(true)));

        click(&mut session, Button::Round(true));

        assert_eq!(lens_of(&session)[1].size(), Size { width: 160, height: 160 });

        session.key(Key::Delete, NO_MODIFIERS);
        session.key(Key::Z, NO_MODIFIERS);
        drag(&mut session, point(600, 300), point(640, 340));

        assert_eq!(lens_of(&session)[1].size(), Size { width: 80, height: 80 });
    }

    #[test]
    fn a_picked_mosaic_turns_into_a_lens_over_the_same_detail_and_back() {
        let area = Rect { left: 700, top: 300, right: 780, bottom: 330 };
        let mut session = selected();
        session.key(Key::X, NO_MODIFIERS);
        drag(&mut session, area.origin(), point(area.right, area.bottom));
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, area.center(), area.center());
        click(&mut session, Button::Variant(Tool::Stroke(Stroke::Magnifier)));

        assert_eq!(lens_of(&session)[0], area);

        click(&mut session, Button::Variant(Tool::Stroke(Stroke::Pixelate)));

        assert_eq!(shape_bounds(&session), [area]);
    }

    #[test]
    fn nudging_a_lens_by_the_edge_of_the_area_moves_it_by_one_pixel_and_not_by_its_shadow() {
        let mut session = magnifying(point(410, 110), point(490, 140));
        let before = lens_of(&session);
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, before[1].center(), before[1].center());
        session.key(Key::Right, NO_MODIFIERS);

        assert_eq!(lens_of(&session), before.map(|area| area.translated(point(1, 0))));
    }

    #[test]
    fn hiding_what_a_lens_shows_repaints_the_lens() {
        let mut session = magnifying(point(500, 200), point(580, 230));
        let glass = lens_of(&session)[1];
        session.key(Key::X, NO_MODIFIERS);
        session.take_dirty();
        drag(&mut session, point(490, 190), point(560, 240));

        assert_eq!(session.shapes().count(), 2);
        assert!(session.take_dirty().iter().any(|area| area.intersection(glass) == Some(glass)));
    }

    #[test]
    fn b_takes_the_blur_and_a_drag_blurs_the_dragged_part_without_reading_the_text() {
        let blur = Button::Tool(Tool::Stroke(Stroke::Blur));
        let mut session = selected();
        session.key(Key::B, NO_MODIFIERS);
        drag(&mut session, point(700, 300), point(800, 350));
        let drawn = session.shapes().last().map(drawing_of);

        assert!(toolbar_buttons(&session).contains(&blur) && is_active(&session, blur));
        assert_eq!(drawn, Some(vec![Drawn::Blurred(Rect { left: 700, top: 300, right: 800, bottom: 350 }, 8)]));
        assert_eq!(session.area_to_read(), None);
    }

    #[test]
    fn the_options_row_comes_with_a_tool_and_goes_with_it() {
        let mut session = selected();

        assert_eq!(bar_of(&session).title, None);

        click(&mut session, PEN);
        let title = bar_of(&session).title.unwrap();

        assert_eq!((title.name.text.as_str(), title.key.map(|key| key.text).as_deref()), ("Caneta", Some("P")));
        assert!(toolbar_buttons(&session).contains(&Button::Size(1)));

        click(&mut session, PEN);

        assert_eq!(bar_of(&session).title, None);
    }

    #[test]
    fn the_buttons_of_the_first_row_stay_in_place_when_the_options_open() {
        let mut session = selected();
        let before = area_of(&session, TEXT);
        click(&mut session, TEXT);

        assert_eq!(area_of(&session, TEXT), before);
    }

    #[test]
    fn choosing_the_variant_in_hand_again_keeps_it() {
        let mut session = selected();
        click(&mut session, LINE);
        click(&mut session, Button::Variant(Tool::Stroke(Stroke::Line)));

        assert!(is_active(&session, LINE));
    }

    #[test]
    fn a_picked_drawing_brings_its_own_options_with_a_bin_that_deletes_it() {
        let mut session = with_line();
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(600, 200), point(600, 200));
        let title = bar_of(&session).title.unwrap();

        assert_eq!((title.name.text.as_str(), title.key), ("Linha", None));

        click(&mut session, Button::Delete);

        assert_eq!(session.shapes().count(), 0);
        assert_eq!(bar_of(&session).title, None);
    }

    #[test]
    fn taking_a_tool_repaints_only_the_toolbar() {
        let mut session = selected();
        session.take_dirty();
        click(&mut session, PEN);
        let panel = bar_of(&session).panel;

        assert!(session.take_dirty().iter().all(|area| panel.union(*area) == panel));
    }

    #[test]
    fn the_options_light_the_color_and_the_nearest_size() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::Color(3));
        click(&mut session, Button::Size(2));

        assert!(is_active(&session, Button::Color(3)));
        assert!(is_active(&session, Button::Size(2)));
        assert!(is_active(&session, PEN));
    }

    #[test]
    fn the_palette_shows_the_picked_shapes_color_until_it_is_let_go() {
        let mut session = with_line();
        click(&mut session, Button::Color(3));
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(600, 200), point(600, 200));

        assert!(is_active(&session, Button::Color(0)));
        assert!(!is_active(&session, Button::Color(3)));

        session.key(Key::Escape, NO_MODIFIERS);

        assert!(is_active(&session, Button::Color(3)));
    }

    #[test]
    fn the_sizes_show_the_picked_shapes_own_thickness_until_it_is_let_go() {
        let mut session = selected();
        session.key(Key::A, NO_MODIFIERS);
        click(&mut session, Button::Size(0));
        drag(&mut session, point(500, 350), point(700, 350));
        click(&mut session, Button::Size(2));
        drag(&mut session, point(500, 200), point(700, 200));
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(600, 350), point(600, 350));

        assert!(is_active(&session, Button::Size(0)));
        assert!(!is_active(&session, Button::Size(2)));

        drag(&mut session, point(600, 200), point(600, 200));

        assert!(is_active(&session, Button::Size(2)));

        drag(&mut session, point(600, 350), point(600, 350));
        session.take_dirty();
        session.wheel(10);
        let panel = bar_of(&session).panel;

        assert!(is_active(&session, Button::Size(2)));
        assert!(session.take_dirty().iter().any(|area| area.intersection(panel) == Some(panel)));
    }

    #[test]
    fn the_wheel_thickens_the_picked_shape_and_leaves_the_tools_thickness_alone() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        session.wheel(2);

        assert_eq!(shape_bounds(&session), vec![drawn[0].inflated(1)]);

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), drawn);

        drag(&mut session, point(500, 350), point(700, 350));

        assert_eq!(shape_bounds(&session)[1], Rect::spanning(point(500, 350), point(700, 350)).inflated(4));
    }

    fn drag_holding_shift(session: &mut CaptureSession, from: Point, to: Point) {
        session.press(from, SHIFT);
        session.move_to(to, SHIFT);
        session.release();
    }

    #[test]
    fn shift_lays_the_dragged_end_of_a_picked_line_on_the_nearest_eighth_of_a_turn() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        drag_holding_shift(&mut session, point(700, 200), point(700, 300));

        assert_eq!(shape_bounds(&session), vec![Rect::spanning(point(500, 200), point(650, 350)).inflated(4)]);
    }

    #[test]
    fn shift_squares_a_rectangle_and_lays_a_line_on_the_nearest_eighth_of_a_turn() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Rectangle)));
        drag_holding_shift(&mut session, point(500, 200), point(600, 250));
        click(&mut session, LINE);
        drag_holding_shift(&mut session, point(500, 400), point(700, 420));
        let [square, line] = shape_bounds(&session)[..] else { panic!("two shapes") };

        assert_eq!(square, Rect::spanning(point(500, 200), point(600, 300)).inflated(4));
        assert_eq!(line, Rect::spanning(point(500, 400), point(700, 400)).inflated(4));
    }

    #[test]
    fn shift_lays_a_pen_stroke_straight_from_where_it_started() {
        let mut session = selected();
        click(&mut session, PEN);
        session.press(point(500, 200), NO_MODIFIERS);
        session.move_to(point(560, 260), NO_MODIFIERS);
        session.move_to(point(700, 206), SHIFT);
        session.release();

        assert_eq!(shape_bounds(&session), vec![Rect::spanning(point(500, 200), point(700, 200)).inflated(4)]);
    }

    #[test]
    fn while_shift_holds_a_stroke_straight_a_guide_runs_on_past_it_with_its_angle_by_the_pointer() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Marker)));
        session.press(point(500, 300), NO_MODIFIERS);
        session.move_to(point(600, 204), SHIFT);
        let guide = session.chrome().and_then(|chrome| chrome.guide).expect("a guide");

        assert_eq!(guide.from, point(500, 300));
        assert_eq!(guide.to, point(500 + 98 + 34, 300 - 98 - 34));
        assert_eq!(guide.label.text, "45°");
        assert_eq!(guide.label.area.origin(), point(616, 220));
    }

    #[test]
    fn the_guide_goes_away_when_shift_is_let_go_and_when_the_stroke_ends() {
        let mut session = selected();
        click(&mut session, LINE);
        session.press(point(500, 300), NO_MODIFIERS);
        session.move_to(point(700, 310), SHIFT);
        session.take_dirty();
        session.move_to(point(700, 320), NO_MODIFIERS);
        let cleared = session.take_dirty();

        assert_eq!(session.chrome().and_then(|chrome| chrome.guide), None);
        assert!(cleared.iter().any(|area| area.contains(point(730, 300))));

        session.move_to(point(700, 310), SHIFT);
        session.release();

        assert_eq!(session.chrome().and_then(|chrome| chrome.guide), None);
    }

    #[test]
    fn the_tip_of_a_drawing_tool_says_what_shift_does() {
        let mut session = selected();
        session.move_to(center_of(&session, PEN), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session).map(|tip| tip.text), Some("Caneta (P) · Shift deixa reto".to_owned()));
    }

    #[test]
    fn shift_with_an_arrow_key_nudges_the_picked_shape_ten_pixels() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        session.key(Key::Left, SHIFT);

        assert_eq!(shape_bounds(&session), vec![drawn[0].translated(point(-10, 0))]);
    }

    #[test]
    fn arrow_keys_nudge_the_picked_shape_instead_of_the_selection() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        session.key(Key::Right, NO_MODIFIERS);
        session.key(Key::Down, NO_MODIFIERS);

        assert_eq!(shape_bounds(&session), vec![drawn[0].translated(point(1, 1))]);
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn pressing_a_shape_or_its_end_without_moving_it_leaves_no_step_to_undo() {
        let mut session = with_line();
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(600, 200), point(600, 200));
        drag(&mut session, point(700, 200), point(700, 200));
        session.key(Key::Z, CONTROL);

        assert_eq!(session.shapes().count(), 0);
    }

    #[test]
    fn an_arrow_key_that_cannot_move_the_shape_past_the_edge_leaves_no_step_to_undo() {
        let mut session = fresh();
        drag(&mut session, point(400, 0), point(1000, 500));
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Line)));
        drag(&mut session, point(600, 50), point(600, 250));
        drag(&mut session, point(600, 150), point(600, 50));
        session.key(Key::Up, SHIFT);
        let at_the_edge = shape_bounds(&session)[0];
        drag(&mut session, point(800, 300), point(900, 300));
        session.key(Key::Escape, NO_MODIFIERS);
        session.press(at_the_edge.center(), NO_MODIFIERS);
        session.release();
        session.key(Key::Up, NO_MODIFIERS);
        session.key(Key::Z, CONTROL);

        assert_eq!(at_the_edge.top, 0);
        assert_eq!(shape_bounds(&session), vec![at_the_edge]);
    }

    #[test]
    fn wheel_turns_in_a_row_on_the_picked_shape_are_undone_in_one_step_apart_from_arrow_keys() {
        let mut session = with_line();
        session.press(point(600, 200), NO_MODIFIERS);
        session.release();
        let drawn = shape_bounds(&session);
        (0..3).for_each(|_| session.wheel(1));
        let thickened = shape_bounds(&session);
        session.key(Key::Down, NO_MODIFIERS);
        session.key(Key::Z, CONTROL);

        assert_ne!(thickened, drawn);
        assert_eq!(shape_bounds(&session), thickened);

        session.key(Key::Z, CONTROL);
        assert_eq!(shape_bounds(&session), drawn);
    }

    #[test]
    fn a_choice_that_changes_nothing_on_the_picked_shapes_leaves_no_step_to_undo() {
        let picked: fn(&mut CaptureSession) = |session| {
            session.press(point(600, 200), NO_MODIFIERS);
            session.release();
        };
        let gathered: fn(&mut CaptureSession) = |session| {
            click(session, Button::Tool(Tool::Select));
            session.key(Key::A, CONTROL);
        };

        for choose in [picked, gathered] {
            let steps_after = |times: usize| {
                let mut session = with_line();
                drag(&mut session, point(500, 300), point(700, 300));
                choose(&mut session);
                let mut steps = 0;

                for _ in 0..times {
                    click(&mut session, Button::Color(3));
                    click(&mut session, Button::Size(0));
                }

                for _ in 0..times {
                    session.wheel(-100);
                    session.layers.end_step();
                }

                while session.layers.can_undo() {
                    session.key(Key::Z, CONTROL);
                    steps += 1;
                }

                steps
            };

            assert_eq!(steps_after(3), steps_after(1));
        }
    }

    #[test]
    fn arrow_keys_in_a_row_on_the_picked_shape_are_undone_in_one_step() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        session.key(Key::Right, NO_MODIFIERS);
        session.key(Key::Right, NO_MODIFIERS);
        session.key(Key::Down, SHIFT);
        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), drawn);

        session.key(Key::Y, CONTROL);
        assert_eq!(shape_bounds(&session), vec![drawn[0].translated(point(2, 10))]);
    }

    #[test]
    fn a_picked_line_has_a_handle_on_each_end_and_dragging_one_moves_only_that_end() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);

        assert_eq!(outlines(&session).0, None);
        assert_eq!(picked_handles(&session).len(), 2);

        drag(&mut session, point(701, 199), point(700, 300));

        assert_eq!(shape_bounds(&session), vec![Rect::spanning(point(500, 200), point(700, 300)).inflated(4)]);

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), drawn);
    }

    fn colors_of_the_panel(session: &CaptureSession) -> Option<ColorChrome> {
        session.chrome().and_then(|chrome| chrome.color_panel)
    }

    fn color_on(session: &CaptureSession, button: Button) -> Option<Color> {
        let items = session.chrome().unwrap().toolbar.unwrap().items;

        items.into_iter().find(|item| item.button == button).unwrap().color
    }

    fn with_a_picked_line() -> CaptureSession {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));

        session
    }

    fn own(number: u32) -> Color {
        Color::from_bgra(number)
    }

    fn write_code(session: &mut CaptureSession, code: &str) {
        let field = colors_of_the_panel(session).unwrap().code.area.center();
        drag(session, field, field);
        code.encode_utf16().for_each(|unit| session.type_unit(unit));
    }

    #[test]
    fn the_circle_after_black_opens_the_colors_and_closes_them() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::AnyColor);
        let panel = colors_of_the_panel(&session).unwrap();
        let bar = session.chrome().unwrap().toolbar.unwrap().panel;

        assert_eq!((panel.panel.right, panel.panel.top), (bar.right, bar.bottom + TIP_GAP));
        assert_eq!(panel.color, LastChoices::default().own_color());
        assert_eq!(color_on(&session, PEN), Some(panel.color));
        assert!(is_active(&session, Button::AnyColor));

        click(&mut session, Button::AnyColor);

        assert_eq!(colors_of_the_panel(&session), None);
        assert!(is_active(&session, Button::AnyColor));
    }

    #[test]
    fn a_picked_drawing_changes_while_the_color_is_pulled_and_one_undo_brings_it_back() {
        let mut session = with_a_picked_line();
        let before = colors(&session);
        click(&mut session, Button::AnyColor);
        let square = colors_of_the_panel(&session).unwrap().shades.square;
        session.press(square.center(), NO_MODIFIERS);
        session.move_to(point(square.right - 1, square.top), NO_MODIFIERS);
        let pulled = colors(&session);
        session.move_to(point(square.right + 300, square.bottom + 300), NO_MODIFIERS);
        session.release();

        assert_eq!(pulled, vec![colors_of_the_panel(&session).unwrap().shades.pure]);
        assert_eq!(colors(&session), vec![own(0)]);

        session.key(Key::Z, CONTROL);

        assert_eq!(colors(&session), before);
        assert_eq!(colors_of_the_panel(&session), None);
    }

    #[test]
    fn each_opening_of_the_colors_is_an_undo_step_of_its_own() {
        let mut session = with_a_picked_line();

        for code in ["111111", "222222"] {
            click(&mut session, Button::AnyColor);
            write_code(&mut session, code);
            click(&mut session, Button::AnyColor);
        }

        session.key(Key::Z, CONTROL);

        assert_eq!(colors(&session), vec![own(0x11_1111)]);
    }

    #[test]
    fn keys_go_to_the_code_only_after_a_click_on_it_and_enter_copies_nothing() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::AnyColor);
        write_code(&mut session, "1a73e8");
        let reaction = session.key(Key::Enter, NO_MODIFIERS);
        session.type_unit(0x0D);

        assert_eq!(reaction, Reaction::Continue);
        assert_eq!(color_on(&session, PEN), Some(own(0x1A_73E8)));
        assert!(!session.is_writing_a_color() && colors_of_the_panel(&session).is_some());

        session.key(Key::A, NO_MODIFIERS);

        assert_eq!(colors_of_the_panel(&session), None);
        assert!(is_active(&session, Button::Tool(Tool::Stroke(Stroke::Arrow))));
    }

    #[test]
    fn escape_leaves_the_picking_then_the_colors_and_only_then_the_tool() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::AnyColor);
        let pick = colors_of_the_panel(&session).unwrap().pick.area.center();
        drag(&mut session, pick, pick);
        let mut left = || {
            session.key(Key::Escape, NO_MODIFIERS);

            (colors_of_the_panel(&session).map(|colors| colors.pick.is_on), session.tool.is_some())
        };

        assert_eq!([left(), left(), left()], [(Some(false), true), (None, true), (None, false)]);
    }

    #[test]
    fn a_click_on_the_capture_takes_its_color_without_drawing() {
        let mut session = with_a_picked_line();
        session.turn_off_loupe();
        click(&mut session, Button::AnyColor);
        let pick = colors_of_the_panel(&session).unwrap().pick.area.center();
        let named = tip_over_the_panel(&mut session, pick).map(|tip| tip.text);
        let anywhere = point(AREA.left - 200, AREA.top + 30);
        drag(&mut session, pick, pick);
        session.move_to(anywhere, NO_MODIFIERS);

        assert_eq!(named.as_deref(), Some(PORTUGUESE.color_from_capture));
        assert_eq!(session.loupe().map(|loupe| loupe.pixel), Some(anywhere));
        assert_eq!(session.cursor_at(anywhere, NO_MODIFIERS), Cursor::Crosshair);

        drag(&mut session, anywhere, anywhere);

        assert_eq!((session.take_wanted_pixel(), session.take_wanted_pixel()), (Some(anywhere), None));

        session.receive_pixel(own(0x12_3456));

        assert_eq!(colors(&session), vec![own(0x12_3456)]);
        assert!(session.picking.picked().is_some() && session.loupe().is_none());
        assert!(!colors_of_the_panel(&session).unwrap().pick.is_on);
    }

    #[test]
    fn drawing_right_after_choosing_closes_the_colors_and_draws() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::AnyColor);
        write_code(&mut session, "1a73e8");
        drag(&mut session, point(450, 150), point(550, 250));

        assert_eq!(colors_of_the_panel(&session), None);
        assert_eq!(colors(&session), vec![own(0x1A_73E8)]);
    }

    #[test]
    fn a_text_being_typed_takes_the_color_and_goes_on() {
        let mut session = selected();
        click(&mut session, TEXT);
        drag(&mut session, point(450, 150), point(450, 150));
        session.type_unit(u16::from(b'a'));
        click(&mut session, Button::AnyColor);
        write_code(&mut session, "1a73e8");
        session.type_unit(0x0D);
        session.type_unit(u16::from(b'b'));
        let text = session.typing.text().unwrap();

        assert_eq!((text.content(), text.font().color), ("ab", own(0x1A_73E8)));
    }

    #[test]
    fn the_circle_keeps_the_last_color_while_another_tool_has_its_own() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::AnyColor);
        write_code(&mut session, "1a73e8");
        click(&mut session, TEXT);

        assert!(!is_active(&session, Button::AnyColor));
        assert_eq!(color_on(&session, Button::AnyColor), Some(own(0x1A_73E8)));
        assert_eq!(color_on(&session, TEXT), Some(PALETTE[0]));
    }

    #[test]
    fn a_change_in_the_colors_repaints_the_panel_and_nothing_does_when_nothing_changes() {
        let mut session = selected();
        click(&mut session, PEN);
        session.take_dirty();
        click(&mut session, Button::AnyColor);
        let panel = colors_of_the_panel(&session).unwrap().panel;

        assert!(session.take_dirty().iter().any(|area| area.union(panel) == *area));
        assert!(session.take_dirty().is_empty());

        session.key(Key::Escape, NO_MODIFIERS);

        assert!(session.take_dirty().iter().any(|area| area.union(panel) == *area));
    }

    #[test]
    fn a_swatch_recolors_the_picked_shape_and_undo_brings_its_color_back() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        click(&mut session, Button::Color(3));

        assert_eq!(colors(&session), vec![PALETTE[3]]);

        session.key(Key::Z, CONTROL);

        assert_eq!(colors(&session), vec![PALETTE[0]]);
    }

    const MARKER: Button = Button::Tool(Tool::Stroke(Stroke::Marker));

    #[test]
    fn each_tool_draws_in_its_own_color() {
        let mut session = with_line();
        click(&mut session, MARKER);
        drag(&mut session, point(500, 350), point(700, 350));
        click(&mut session, LINE);
        drag(&mut session, point(500, 400), point(700, 400));

        assert_eq!(colors(&session), vec![PALETTE[0], PALETTE[1], PALETTE[0]]);
    }

    #[test]
    fn the_next_capture_starts_with_the_colors_and_sizes_last_used() {
        let mut session = with_line();
        click(&mut session, Button::Color(3));
        click(&mut session, Button::Size(2));
        let mut next = selected();
        next.keep_choices(session.choices());
        click(&mut next, LINE);

        assert!(is_active(&next, Button::Color(3)));
        assert!(is_active(&next, Button::Size(2)));

        click(&mut next, MARKER);

        assert!(is_active(&next, Button::Color(1)));
        assert!(is_active(&next, Button::Size(1)));
    }

    #[test]
    fn recoloring_a_drawing_teaches_its_own_tool_and_leaves_the_one_in_hand_alone() {
        let mut session = with_line();
        click(&mut session, MARKER);
        drag(&mut session, point(600, 200), point(600, 200));
        click(&mut session, Button::Color(3));
        session.key(Key::Escape, NO_MODIFIERS);
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!(colors(&session), vec![PALETTE[3]]);
        assert!(is_active(&session, Button::Color(1)));

        click(&mut session, LINE);

        assert!(is_active(&session, Button::Color(3)));
    }

    const BADGE: Button = Button::Tool(Tool::Badge);

    fn place(session: &mut CaptureSession, at: Point) {
        session.press(at, NO_MODIFIERS);
        session.release();
    }

    fn numbers(session: &CaptureSession) -> Vec<Option<usize>> {
        session.shapes().map(|shape| shape.number()).collect()
    }

    fn badges_at(xs: &[i32]) -> CaptureSession {
        let mut session = selected();
        session.key(Key::N, NO_MODIFIERS);
        xs.iter().for_each(|x| place(&mut session, point(*x, 200)));

        session
    }

    #[test]
    fn a_picked_number_keeps_its_frame_and_moves_or_drops_its_pointer_by_the_pointer_handle() {
        let mut session = badges_at(&[]);
        drag(&mut session, point(500, 200), point(600, 200));
        place(&mut session, point(500, 200));
        let handles = session.chrome().map(|chrome| (chrome.picked_handles.len(), chrome.pull_handle.is_some()));
        drag(&mut session, point(600, 200), point(500, 300));
        let moved = session.shapes().find_map(|shape| shape.pointer());
        drag(&mut session, point(500, 300), point(505, 205));

        assert_eq!(handles, Some((8, true)));
        assert_eq!(moved, Some(point(500, 300)));
        assert_eq!(numbers(&session), vec![Some(1)]);
        assert_eq!(session.shapes().map(|shape| shape.bounds().width()).collect::<Vec<_>>(), vec![30]);
    }

    #[test]
    fn hovering_the_rim_of_a_picked_number_shows_a_grip_and_a_hint_that_pull_out_a_pointer() {
        let mut session = badges_at(&[500]);
        place(&mut session, point(500, 200));
        let before = session.chrome().map(|chrome| chrome.pull_handle.is_some());
        session.move_to(point(509, 209), NO_MODIFIERS);
        let on_the_rim = session.chrome().map(|chrome| (chrome.pull_handle.is_some(), chrome.tip.is_some()));
        drag(&mut session, point(509, 209), point(600, 300));

        assert_eq!(before, Some(false));
        assert_eq!(on_the_rim, Some((true, true)));
        assert_eq!(numbers(&session), vec![Some(1)]);
        assert_eq!(session.shapes().find_map(|shape| shape.pointer()), Some(point(600, 300)));
    }

    #[test]
    fn the_frame_of_a_picked_number_leaves_its_pointer_out_and_resizing_keeps_the_tip() {
        let mut session = badges_at(&[]);
        drag(&mut session, point(500, 200), point(600, 300));
        place(&mut session, point(500, 200));
        let outline = session.chrome().and_then(|chrome| chrome.picked_outline);
        drag(&mut session, point(519, 219), point(539, 239));

        assert!(outline.is_some_and(|outline| outline.right < 540 && outline.bottom < 240));
        assert_eq!(session.shapes().find_map(|shape| shape.pointer()), Some(point(600, 300)));
        assert!(session.shapes().all(|shape| shape.frame().width() > 30));
    }

    #[test]
    fn a_corner_of_a_picked_number_still_resizes_it() {
        let mut session = badges_at(&[500]);
        place(&mut session, point(500, 200));
        drag(&mut session, point(519, 219), point(549, 249));

        assert!(session.shapes().all(|shape| shape.bounds().width() > 30));
        assert_eq!(session.shapes().find_map(|shape| shape.pointer()), None);
    }

    #[test]
    fn n_picks_the_badge_tool_and_a_drag_points_the_next_number_at_where_it_is_let_go() {
        let mut session = badges_at(&[500]);
        drag(&mut session, point(600, 200), point(700, 300));
        let second = session.shapes().nth(1);

        assert!(is_active(&session, BADGE));
        assert_eq!(numbers(&session), vec![Some(1), Some(2)]);
        assert!(second.is_some_and(|badge| badge.is_hit(point(600, 200), 0) && badge.is_hit(point(700, 300), 0)));
        assert_eq!(session.shapes().next().map(|badge| badge.bounds().width()), Some(30));
    }

    #[test]
    fn deleting_a_badge_renumbers_and_repaints_the_ones_after_it() {
        let mut session = badges_at(&[500, 600, 700]);
        place(&mut session, point(600, 200));
        session.take_dirty();
        session.key(Key::Delete, NO_MODIFIERS);

        assert_eq!(numbers(&session), vec![Some(1), Some(2)]);
        assert!(session.take_dirty().iter().any(|area| area.contains(point(700, 200))));

        session.key(Key::Z, CONTROL);

        assert_eq!(numbers(&session), vec![Some(1), Some(2), Some(3)]);
    }

    #[test]
    fn undoing_a_badge_gives_its_number_to_the_next_click() {
        let mut session = badges_at(&[500, 600]);
        session.key(Key::Z, CONTROL);
        place(&mut session, point(800, 200));

        assert_eq!(numbers(&session), vec![Some(1), Some(2)]);
    }

    fn press_on(session: &mut CaptureSession, area: Rect) {
        session.press(area.center(), NO_MODIFIERS);
        session.release();
    }

    fn open_size_form(session: &mut CaptureSession) {
        let chevron = session.chrome().and_then(|chrome| chrome.size_badge).unwrap().chevron;
        session.move_to(chevron.center(), NO_MODIFIERS);
        press_on(session, chevron);
    }

    fn size_form(session: &CaptureSession) -> Option<FormChrome> {
        session.chrome().and_then(|chrome| chrome.size_form)
    }

    fn type_digits(session: &mut CaptureSession, digits: &str) {
        digits.encode_utf16().for_each(|unit| session.type_unit(unit));
    }

    #[test]
    fn the_chevron_beside_the_size_shows_its_tip_and_opens_the_form_with_the_current_size() {
        let mut session = selected();
        let chevron = session.chrome().and_then(|chrome| chrome.size_badge).unwrap().chevron;
        session.move_to(chevron.center(), NO_MODIFIERS);
        session.show_tip();
        let shown_tip = tip(&session).map(|tip| tip.text);
        press_on(&mut session, chevron);
        let fields = size_form(&session).unwrap().fields;

        assert_eq!(shown_tip.as_deref(), Some("Tamanho exato e proporção"));
        assert_eq!(fields.iter().map(|field| field.text.text.as_str()).collect::<Vec<_>>(), ["600", "400"]);
        assert!(session.chrome().and_then(|chrome| chrome.size_badge).is_some_and(|badge| badge.is_open));
    }

    #[test]
    fn the_open_form_has_no_tip_over_it_and_no_window_outlined_around_it() {
        let mut session = with_windows();
        drag(&mut session, point(400, 300), point(1000, 600));
        let chevron = session.chrome().and_then(|chrome| chrome.size_badge).unwrap().chevron;
        session.move_to(chevron.center(), NO_MODIFIERS);
        let over_the_label = window_outline(&session);
        open_size_form(&mut session);
        session.show_tip();
        let over_the_form = tip(&session);
        session.move_to(point(1200, 700), NO_MODIFIERS);

        assert_eq!((over_the_label, over_the_form, window_outline(&session)), (None, None, None));
    }

    #[test]
    fn typed_sides_replace_the_shown_ones_and_enter_applies_them_with_a_short_confirmation() {
        let mut session = selected();
        open_size_form(&mut session);
        type_digits(&mut session, "640");
        session.key(Key::Tab, NO_MODIFIERS);
        type_digits(&mut session, "480");
        session.key(Key::Enter, NO_MODIFIERS);
        let confirmed = session.chrome().and_then(|chrome| chrome.size_badge).map(|badge| badge.is_confirmed);
        let starts_the_timer = session.takes_confirmation();
        session.end_confirmation();
        let afterwards = session.chrome().and_then(|chrome| chrome.size_badge).map(|badge| badge.is_confirmed);

        assert_eq!(session.selection(), Some(Rect { left: 400, top: 100, right: 1040, bottom: 580 }));
        assert_eq!(size_form(&session), None);
        assert_eq!((confirmed, starts_the_timer, afterwards), (Some(true), true, Some(false)));
    }

    #[test]
    fn a_ratio_ties_the_height_to_the_width_and_keeps_a_resized_area_in_shape() {
        let mut session = selected();
        open_size_form(&mut session);
        let wide = size_form(&session).unwrap().ratios[3].area;
        press_on(&mut session, wide);
        let height = size_form(&session).unwrap().fields[1].text.text.clone();
        let chip = session.chrome().and_then(|chrome| chrome.size_badge).and_then(|badge| badge.chip);
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(AREA.right, AREA.bottom), point(1080, 300));

        assert_eq!(height, "338");
        assert_eq!(chip.map(|chip| chip.text.text).as_deref(), Some("16:9"));
        assert_eq!(size_form(&session), None);
        assert_eq!(session.selection(), Some(Rect { left: 400, top: 100, right: 1080, bottom: 483 }));
    }

    #[test]
    fn a_ready_size_applies_at_once_and_a_press_outside_only_closes_the_form() {
        let mut session = selected();
        open_size_form(&mut session);
        let hd = size_form(&session).unwrap().presets[0].area;
        press_on(&mut session, hd);
        let applied = session.selection();
        open_size_form(&mut session);
        press_on(&mut session, Rect::sized(point(10, 1000), Size { width: 4, height: 4 }));

        assert_eq!(applied, Some(Rect { left: 400, top: 100, right: 1680, bottom: 820 }));
        assert_eq!((session.selection(), size_form(&session)), (applied, None));
    }

    #[test]
    fn keys_go_to_the_open_form_and_not_to_the_tools() {
        let mut session = selected();
        open_size_form(&mut session);
        session.key(Key::P, NO_MODIFIERS);
        type_digits(&mut session, "p");

        assert_eq!(session.tool, None);
        assert_eq!(size_form(&session).unwrap().fields[0].text.text, "600");
    }

    fn size_badge(session: &CaptureSession) -> SizeBadge {
        session.chrome().and_then(|chrome| chrome.size_badge).unwrap()
    }

    #[test]
    fn the_lock_beside_the_chevron_keeps_the_area_from_moving_or_resizing_and_hides_its_grips() {
        let mut session = selected();
        let lock = size_badge(&session).lock;
        session.move_to(lock.center(), NO_MODIFIERS);
        session.show_tip();
        let tip_before = tip(&session).map(|tip| tip.text);
        press_on(&mut session, lock);
        let chrome = session.chrome().unwrap();
        drag(&mut session, point(AREA.right, AREA.bottom), point(1200, 700));
        drag(&mut session, point(700, 300), point(900, 400));
        session.key(Key::Right, NO_MODIFIERS);
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(tip_before.as_deref(), Some("Travar a área (não move nem redimensiona)"));
        assert!(chrome.size_badge.is_some_and(|badge| badge.is_locked) && chrome.grips.is_none());
        assert_eq!(session.selection(), Some(AREA));
        assert_eq!(session.cursor_at(point(700, 300), NO_MODIFIERS), Cursor::Arrow);
    }

    #[test]
    fn a_locked_area_lets_a_tool_draw_right_on_its_edge_and_a_second_click_unlocks_it() {
        let mut session = selected();
        let lock = size_badge(&session).lock;
        press_on(&mut session, lock);
        click(&mut session, PEN);
        drag(&mut session, point(AREA.left, AREA.top + 50), point(AREA.left + 100, AREA.top + 50));
        let drawn = session.shapes().count();
        session.move_to(lock.center(), NO_MODIFIERS);
        session.show_tip();
        let tip_while_locked = tip(&session).map(|tip| tip.text);
        press_on(&mut session, lock);

        assert_eq!((session.selection(), drawn), (Some(AREA), 1));
        assert_eq!(tip_while_locked.as_deref(), Some("Destravar a área"));
        assert!(!size_badge(&session).is_locked && session.chrome().is_some_and(|chrome| chrome.grips.is_some()));
    }
}
