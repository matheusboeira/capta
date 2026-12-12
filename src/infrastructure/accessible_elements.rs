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

const QUESTION_INTERVAL: Duration = Duration::from_millis(30);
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
        self.worker.get().and_then(Worker::found)
    }
}

#[derive(Clone, Copy)]
struct Question {
    capture: u64,
    at: Point,
    window: Rect,
}

struct Worker {
    questions: Sender<Question>,
    answers: Receiver<FoundElement>,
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

    fn found(&self) -> Option<FoundElement> {
        self.answers.try_iter().last()
    }
}

fn answer_questions(search: Search, questions: Receiver<Question>, answers: Sender<FoundElement>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut known = KnownWindow::default();
    let mut last_search = None;

    for first in questions.iter() {
        thread::sleep(rest_after(last_search));
        let question = questions.try_iter().last().unwrap_or(first);
        last_search = Some(Instant::now());
        let element = search(&mut known, question);
        let answer = FoundElement { at: question.at, window: question.window, element };

        if answers.send(answer).is_err() {
            return;
        }
    }
}

fn rest_after(last_search: Option<Instant>) -> Duration {
    last_search.map_or(Duration::ZERO, |started| QUESTION_INTERVAL.saturating_sub(started.elapsed()))
}

#[derive(Default)]
struct KnownWindow {
    last: Option<((u64, Rect), HWND)>,
}

impl KnownWindow {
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
    let handle = known.framed_by(capture, window)?;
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
    const SLOW_SPOT: i32 = 1;
    const DELAYS: [Duration; 2] = [Duration::ZERO, Duration::from_millis(130)];
    const POLL: Duration = Duration::from_millis(10);
    const POLLS: usize = 100;

    fn dot(at: Point) -> Rect {
        Rect::sized(at, Size { width: 1, height: 1 })
    }

    fn dot_after_a_delay(_known: &mut KnownWindow, question: Question) -> Option<Rect> {
        thread::sleep(DELAYS[usize::from(question.at.x == SLOW_SPOT)]);

        Some(dot(question.at))
    }

    fn ask(worker: &Worker, at: Point) {
        worker.ask(Question { capture: 0, at, window: WINDOW });
    }

    fn polled(worker: &Worker) -> Option<FoundElement> {
        thread::sleep(POLL);

        worker.found()
    }

    #[test]
    fn asking_never_waits_and_the_latest_question_is_answered_later() {
        let worker = Worker::start(dot_after_a_delay);
        let quick_spot = Point { x: 40, y: 40 };
        ask(&worker, Point { x: SLOW_SPOT, y: 0 });
        ask(&worker, quick_spot);

        assert_eq!(worker.found(), None);

        let mut answers = (0..POLLS).filter_map(|_| polled(&worker));

        assert!(answers.any(|found| found.at == quick_spot && found.element == Some(dot(quick_spot))));
    }

    fn answer_to(worker: &Worker, at: Point) -> bool {
        (0..POLLS).filter_map(|_| polled(worker)).any(|found| found.at == at)
    }

    #[test]
    fn a_question_right_after_an_answer_waits_for_the_interval() {
        let worker = Worker::start(dot_after_a_delay);
        let first = Point { x: 40, y: 40 };
        let second = Point { x: 80, y: 80 };
        let clock = Instant::now();
        ask(&worker, first);

        assert!(answer_to(&worker, first));

        ask(&worker, second);

        assert!(answer_to(&worker, second));
        assert!(clock.elapsed() >= QUESTION_INTERVAL);
    }
}
