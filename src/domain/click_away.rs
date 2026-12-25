use super::{
    input::Modifiers,
    shapes::{Stroke, Tool},
};

pub const TOOLS_THAT_LET_GO_FIRST: &[Tool] = &[Tool::Text];

pub const CLICK_SLOP: i32 = 4;

pub fn waits_for_a_drag(tool: Tool, has_something_in_hand: bool, modifiers: Modifiers) -> bool {
    match tool {
        Tool::Stroke(stroke) => !(modifiers.is_control && leaves_a_dot(stroke)),
        Tool::Text | Tool::Badge => has_something_in_hand && !modifiers.is_control,
        Tool::Measure | Tool::Select | Tool::Strip => false,
    }
}

fn leaves_a_dot(stroke: Stroke) -> bool {
    matches!(stroke, Stroke::Pen | Stroke::Marker)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Modifiers = Modifiers { is_control: false, is_shift: false };
    const CONTROL: Modifiers = Modifiers { is_control: true, is_shift: false };

    #[test]
    fn a_click_with_a_stroke_places_nothing_but_the_dot_of_a_control_click() {
        for stroke in [Stroke::Pen, Stroke::Marker, Stroke::Arrow, Stroke::Rectangle, Stroke::Spotlight] {
            assert!(waits_for_a_drag(Tool::Stroke(stroke), false, PLAIN));
        }

        assert!(!waits_for_a_drag(Tool::Stroke(Stroke::Marker), true, CONTROL));
        assert!(waits_for_a_drag(Tool::Stroke(Stroke::Rectangle), false, CONTROL));
    }

    #[test]
    fn a_text_or_a_number_is_placed_by_a_click_unless_it_has_to_let_go_of_something() {
        for tool in [Tool::Text, Tool::Badge] {
            assert!(!waits_for_a_drag(tool, false, PLAIN));
            assert!(waits_for_a_drag(tool, true, PLAIN));
            assert!(!waits_for_a_drag(tool, true, CONTROL));
        }
    }
}
