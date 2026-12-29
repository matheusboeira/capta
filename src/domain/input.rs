use super::geometry::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    A,
    B,
    E,
    G,
    J,
    K,
    L,
    M,
    N,
    P,
    R,
    T,
    U,
    V,
    X,
    Escape,
    Enter,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    C,
    F,
    S,
    Y,
    Z,
    D,
    Tab,
    Space,
    OpenBracket,
    CloseBracket,
    Comma,
    Period,
    Other,
}

impl Key {
    pub fn arrow_step(self) -> Option<Point> {
        match self {
            Key::Left => Some(Point { x: -1, y: 0 }),
            Key::Right => Some(Point { x: 1, y: 0 }),
            Key::Up => Some(Point { x: 0, y: -1 }),
            Key::Down => Some(Point { x: 0, y: 1 }),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub is_control: bool,
    pub is_shift: bool,
}

impl Modifiers {
    pub fn reaches_shapes(self) -> bool {
        !self.is_control
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Crosshair,
    TextBeam,
    Move,
    ResizeHorizontal,
    ResizeVertical,
    ResizeDiagonal,
    ResizeAntiDiagonal,
    Hand,
}
