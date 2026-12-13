use std::{
    cell::{Cell, OnceCell},
    ptr,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::HWND,
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, IDispatch},
            Variant::{VARIANT, VT_DISPATCH, VT_I4},
        },
        UI::{
            Accessibility::{AccessibleObjectFromWindow, IAccessible, ROLE_SYSTEM_STATICTEXT},
            WindowsAndMessaging::{CHILDID_SELF, OBJID_CLIENT},
        },
    },
    core::Interface,
};

use super::screen_areas;
use crate::{
    application::ports::{ElementFinder, FoundElement},
    domain::geometry::{Point, Rect, Size},
};

const REST_BEFORE_ASKING: Duration = Duration::from_millis(50);
const REST_BEFORE_ASKING_AGAIN: Duration = Duration::from_millis(25);
const ASKING_WHILE_MOVING_EVERY: Duration = Duration::from_millis(125);
const SLOW_ANSWER: Duration = Duration::from_millis(150);
const SLOW_ANSWERS_BEFORE_GIVING_UP: u32 = 2;
const DEEPEST_LEVEL: u32 = 64;
const ITSELF: i32 = CHILDID_SELF as i32;
const TEXT_ROLE: i32 = ROLE_SYSTEM_STATICTEXT as i32;

type Search = fn(&mut KnownWindow, Question) -> Option<Rect>;

#[derive(Default)]
pub struct AccessibleElements {
    worker: OnceCell<Worker>,
    capture: Cell<u64>,
}

impl ElementFinder for AccessibleElements {
    fn forget_windows(&self) {
        self.capture.set(self.capture.get() + 1);
    }

    fn look_for(&self, at: Point, window: Rect) {
        let question = Question { capture: self.capture.get(), at, window };
        self.worker.get_or_init(|| Worker::start(element_in_window)).ask(question);
    }

    fn found(&self) -> Option<FoundElement> {
        self.worker.get().and_then(|worker| worker.found(self.capture.get()))
    }
}

#[derive(Clone, Copy)]
struct Question {
    capture: u64,
    at: Point,
    window: Rect,
}

struct Answer {
    capture: u64,
    found: FoundElement,
}

struct Worker {
    questions: Sender<Question>,
    answers: Receiver<Answer>,
}

impl Worker {
    fn start(search: Search) -> Worker {
        let (questions, asked_questions) = mpsc::channel();
        let (given_answers, answers) = mpsc::channel();
        thread::spawn(move || answer_questions(search, asked_questions, given_answers));

        Worker { questions, answers }
    }

    fn ask(&self, question: Question) {
        let _ = self.questions.send(question);
    }

    fn found(&self, capture: u64) -> Option<FoundElement> {
        self.answers.try_iter().filter(|answer| answer.capture == capture).last().map(|answer| answer.found)
    }
}

fn answer_questions(search: Search, questions: Receiver<Question>, answers: Sender<Answer>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut answering = Answering { search, known: KnownWindow::default(), previous: None };

    for first in questions.iter() {
        if answers.send(answering.answer(first, &questions)).is_err() {
            return;
        }
    }
}

struct Answering {
    search: Search,
    known: KnownWindow,
    previous: Option<Rect>,
}

impl Answering {
    fn answer(&mut self, first: Question, questions: &Receiver<Question>) -> Answer {
        let previous = self.previous;
        let question = next_to_ask(first, questions);
        let answer = self.ask(question);
        let may_repeat_the_last_hover = answer.found.element.is_some() && answer.found.element == previous;

        if !may_repeat_the_last_hover {
            return answer;
        }

        self.ask(next_to_ask_after(REST_BEFORE_ASKING_AGAIN, question, questions))
    }

    fn ask(&mut self, question: Question) -> Answer {
        let element = (self.search)(&mut self.known, question);
        self.previous = element;
        let found = FoundElement { at: question.at, window: question.window, element };

        Answer { capture: question.capture, found }
    }
}

fn next_to_ask(first: Question, questions: &Receiver<Question>) -> Question {
    next_to_ask_after(REST_BEFORE_ASKING, first, questions)
}

fn next_to_ask_after(rest: Duration, first: Question, questions: &Receiver<Question>) -> Question {
    let due = Instant::now() + ASKING_WHILE_MOVING_EVERY;
    let wait = || rest.min(due.saturating_duration_since(Instant::now()));
    let mut latest = first;

    while let Ok(newer) = questions.recv_timeout(wait()) {
        latest = newer;
    }

    latest
}

#[derive(Default)]
struct KnownWindow {
    last: Option<((u64, Rect), HWND)>,
    slow_streak: Option<(u64, HWND, u32)>,
    given_up: Vec<(u64, HWND)>,
}

impl KnownWindow {
    fn has_given_up(&self, capture: u64, window: HWND) -> bool {
        self.given_up.contains(&(capture, window))
    }

    fn note_answer_time(&mut self, capture: u64, window: HWND, took: Duration) {
        let same_window = self.slow_streak.filter(|(known, handle, _)| (*known, *handle) == (capture, window));
        let streak = [0, same_window.map_or(0, |(_, _, count)| count) + 1][usize::from(took > SLOW_ANSWER)];
        self.slow_streak = Some((capture, window, streak));

        if streak >= SLOW_ANSWERS_BEFORE_GIVING_UP {
            self.given_up.retain(|(known, _)| *known == capture);
            self.given_up.push((capture, window));
        }
    }

    fn framed_by(&mut self, capture: u64, frame: Rect) -> Option<HWND> {
        let key = (capture, frame);
        let known = self.last.filter(|(known_key, _)| *known_key == key).map(|(_, handle)| handle);
        let handle = known.or_else(|| screen_areas::other_app_window_framed_by(frame))?;
        self.last = Some((key, handle));

        Some(handle)
    }
}

fn element_in_window(known: &mut KnownWindow, question: Question) -> Option<Rect> {
    let Question { capture, at, window } = question;
    let handle = known.framed_by(capture, window).filter(|handle| !known.has_given_up(capture, *handle))?;
    let started = Instant::now();
    let element = element_at(handle, at, window);
    known.note_answer_time(capture, handle, started.elapsed());

    element
}

fn element_at(handle: HWND, at: Point, window: Rect) -> Option<Rect> {
    let root = accessible_window(handle)?;
    let (deepest, child) = deepest_at(root.clone(), at, DEEPEST_LEVEL);

    if deepest == root {
        return None;
    }

    let (element, child) = holder_of_text(deepest, child);

    let Some(area) = location(&element, child).filter(|area| !area.is_empty()) else {
        wake_up(&element, child);
        return None;
    };

    let area = area.intersection(window)?;

    (area != window).then_some(area)
}

enum Hit {
    Deeper(IAccessible),
    Child(i32),
    Nothing,
}

fn accessible_window(window: HWND) -> Option<IAccessible> {
    let mut found = ptr::null_mut();
    unsafe { AccessibleObjectFromWindow(window, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut found) }.ok()?;

    (!found.is_null()).then(|| unsafe { IAccessible::from_raw(found) })
}

fn deepest_at(element: IAccessible, at: Point, levels_left: u32) -> (IAccessible, i32) {
    match hit_test(&element, at) {
        Hit::Deeper(deeper) if deeper != element && levels_left > 0 => deepest_at(deeper, at, levels_left - 1),
        Hit::Child(child) => (element, child),
        Hit::Deeper(_) | Hit::Nothing => (element, ITSELF),
    }
}

fn hit_test(element: &IAccessible, at: Point) -> Hit {
    let Ok(answer) = (unsafe { element.accHitTest(at.x, at.y) }) else {
        return Hit::Nothing;
    };

    match answer.vt() {
        VT_DISPATCH => {
            let deeper = IDispatch::try_from(&answer).and_then(|dispatch| dispatch.cast::<IAccessible>());

            deeper.map_or(Hit::Nothing, Hit::Deeper)
        }
        VT_I4 => number_in(&answer).map_or(Hit::Nothing, Hit::Child),
        _ => Hit::Nothing,
    }
}

fn holder_of_text(element: IAccessible, child: i32) -> (IAccessible, i32) {
    let is_bare_text = child == ITSELF && role_of(&element, child) == Some(TEXT_ROLE);
    let parent = is_bare_text.then(|| unsafe { element.accParent() }.ok()).flatten();
    let holder = parent.and_then(|parent| parent.cast::<IAccessible>().ok());

    holder.map_or((element, child), |holder| (holder, ITSELF))
}

fn role_of(element: &IAccessible, child: i32) -> Option<i32> {
    let role = unsafe { element.get_accRole(&VARIANT::from(child)) }.ok()?;

    number_in(&role)
}

fn number_in(variant: &VARIANT) -> Option<i32> {
    (variant.vt() == VT_I4).then(|| unsafe { variant.Anonymous.Anonymous.Anonymous.lVal })
}

fn location(element: &IAccessible, child: i32) -> Option<Rect> {
    let (mut left, mut top, mut width, mut height) = (0, 0, 0, 0);
    let target = VARIANT::from(child);
    unsafe { element.accLocation(&mut left, &mut top, &mut width, &mut height, &target) }.ok()?;

    Some(Rect::sized(Point { x: left, y: top }, Size { width, height }))
}

fn wake_up(element: &IAccessible, child: i32) {
    let _ = unsafe { element.get_accName(&VARIANT::from(child)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect { left: 0, top: 0, right: 500, bottom: 500 };
    const POLL: Duration = Duration::from_millis(10);
    const POLLS: usize = 100;
    const QUICK: Duration = Duration::from_millis(20);
    const SLOW: Duration = Duration::from_millis(400);
    const SHORT_MOVE: i32 = 4;
    const LONG_MOVE: i32 = 40;

    fn dot_under(_known: &mut KnownWindow, question: Question) -> Option<Rect> {
        Some(Rect::sized(question.at, Size { width: 1, height: 1 }))
    }

    fn ask(worker: &Worker, at: Point) {
        worker.ask(Question { capture: 0, at, window: WINDOW });
    }

    fn polled(worker: &Worker) -> Option<FoundElement> {
        polled_in(worker, 0)
    }

    fn polled_in(worker: &Worker, capture: u64) -> Option<FoundElement> {
        thread::sleep(POLL);

        worker.found(capture)
    }

    fn answers_while_moving(worker: &Worker, moves: i32) -> Vec<FoundElement> {
        (0..moves)
            .filter_map(|step| {
                ask(worker, Point { x: 40 + step, y: 40 });

                polled(worker)
            })
            .collect()
    }

    fn answered_spots(worker: &Worker) -> Vec<Point> {
        (0..POLLS).filter_map(|_| polled(worker)).map(|found| found.at).collect()
    }

    #[test]
    fn a_short_move_is_answered_only_where_the_pointer_rests() {
        let worker = Worker::start(dot_under);
        let clock = Instant::now();
        let answers = answers_while_moving(&worker, SHORT_MOVE);

        assert!(answers.is_empty() && clock.elapsed() < ASKING_WHILE_MOVING_EVERY);
        assert_eq!(answered_spots(&worker), [Point { x: 40 + SHORT_MOVE - 1, y: 40 }]);
    }

    #[test]
    fn while_the_pointer_moves_it_is_asked_at_most_once_in_each_period_and_last_where_it_rests() {
        let worker = Worker::start(dot_under);
        let clock = Instant::now();
        let answers = answers_while_moving(&worker, LONG_MOVE);
        let periods = clock.elapsed().as_millis() / ASKING_WHILE_MOVING_EVERY.as_millis();
        let spots: Vec<Point> = answers.iter().map(|found| found.at).chain(answered_spots(&worker)).collect();

        assert!((2..=periods).contains(&(answers.len() as u128)));
        assert_eq!(spots.last(), Some(&Point { x: 40 + LONG_MOVE - 1, y: 40 }));
    }

    fn answer_to(worker: &Worker, at: Point) -> bool {
        (0..POLLS).filter_map(|_| polled(worker)).any(|found| found.at == at)
    }

    #[test]
    fn an_answer_equal_to_the_last_one_is_asked_again_before_it_is_given() {
        let worker = Worker::start(dot_under);
        let spot = Point { x: 40, y: 40 };
        ask(&worker, spot);

        assert!(answer_to(&worker, spot));

        let clock = Instant::now();
        ask(&worker, spot);

        assert!(answer_to(&worker, spot));
        assert!(clock.elapsed() >= REST_BEFORE_ASKING + REST_BEFORE_ASKING_AGAIN);
    }

    #[test]
    fn an_answer_that_arrives_after_its_capture_closed_is_dropped() {
        let worker = Worker::start(dot_under);
        let (earlier, later) = (Point { x: 10, y: 10 }, Point { x: 20, y: 20 });
        worker.ask(Question { capture: 0, at: earlier, window: WINDOW });
        thread::sleep(3 * REST_BEFORE_ASKING);
        worker.ask(Question { capture: 1, at: later, window: WINDOW });
        let spots: Vec<Point> = (0..POLLS).filter_map(|_| polled_in(&worker, 1)).map(|found| found.at).collect();

        assert_eq!(spots, [later]);
    }

    #[test]
    fn a_window_that_answers_slowly_twice_in_a_row_is_not_asked_again_in_that_capture() {
        let (first, second) = (HWND(1 as _), HWND(2 as _));
        let mut known = KnownWindow::default();
        known.note_answer_time(0, first, SLOW);
        known.note_answer_time(0, first, QUICK);
        known.note_answer_time(0, first, SLOW);

        assert!(!known.has_given_up(0, first));

        known.note_answer_time(0, second, SLOW);
        known.note_answer_time(0, first, SLOW);

        assert!(!known.has_given_up(0, first));

        known.note_answer_time(0, first, SLOW);

        assert!(known.has_given_up(0, first) && !known.has_given_up(0, second));
        assert!(!known.has_given_up(1, first));
    }
}
