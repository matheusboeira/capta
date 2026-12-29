use super::VideoPainter;
use crate::{
    application::{
        video_editor::{Control, VideoEditor},
        video_transport::{Piece, Transport},
    },
    domain::geometry::Rect,
};

const REACH: i32 = 1;
const ENDINGS: [Control; 4] = [Control::Copy, Control::Shrink, Control::Gif, Control::Save];

#[derive(Default)]
pub struct PanelMarks {
    signs: Vec<Sign>,
    ends: Vec<Rect>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Sign {
    look: String,
    area: Rect,
}

impl PanelMarks {
    pub fn changed_since(&self, before: &PanelMarks) -> Vec<Rect> {
        let missing = |signs: &[Sign], others: &[Sign]| {
            let gone = signs.iter().filter(|sign| !others.contains(sign));

            gone.map(|sign| sign.area).collect::<Vec<Rect>>()
        };

        [missing(&before.signs, &self.signs), missing(&self.signs, &before.signs), self.pulled_since(before)].concat()
    }

    fn pulled_since(&self, before: &PanelMarks) -> Vec<Rect> {
        if self.ends.len() != before.ends.len() {
            return self.ends.iter().chain(&before.ends).copied().reduce(Rect::union).into_iter().collect();
        }

        let pairs = self.ends.iter().zip(&before.ends).filter(|(now, before)| now != before);

        pairs.map(|(now, before)| now.union(*before)).collect()
    }
}

impl VideoPainter {
    pub fn marks_on_the_panel(&self, editor: &VideoEditor) -> PanelMarks {
        let kept = editor.montage().kept_from(0);
        let ends = kept.into_iter().flat_map(|piece| editor.layout().cut_handles(piece));
        let row = editor.transport();
        let words = words_of(&row).into_iter().chain(self.words_on_the_tracks(editor));
        let signs = words.map(|(look, area)| Sign { look, area });

        PanelMarks {
            signs: signs
                .chain(signs_of_the_buttons(editor, &row))
                .chain(signs_of_the_lanes(editor))
                .map(|sign| self.around(sign))
                .collect(),
            ends: ends.map(|end| end.inflated(self.px(REACH))).collect(),
        }
    }

    fn around(&self, sign: Sign) -> Sign {
        Sign { area: sign.area.inflated(self.px(REACH)), ..sign }
    }

    fn words_on_the_tracks(&self, editor: &VideoEditor) -> impl Iterator<Item = Piece> {
        let (layout, at) = (editor.layout(), editor.at());
        let head = layout.head(at).union(layout.head_knob(at));
        let tag = self.silent_tag(editor).map(|tag| (String::new(), tag));

        self.bubble(editor).into_iter().chain(tag).chain([(String::new(), head)])
    }
}

fn words_of(row: &Transport) -> Vec<Piece> {
    let [now, total] = &row.clock;
    let field = row.picked.as_ref().and_then(|picked| picked.field).map(|field| (String::new(), field));
    let picked = row.picked.iter().flat_map(|picked| [picked.name.as_ref(), picked.stay.as_ref(), Some(&picked.whole)]);
    let words = [Some(now), Some(total), row.kept.as_ref(), row.hint.as_ref()].into_iter().chain(picked);

    words.flatten().cloned().chain(field).chain([(String::new(), row.divider)]).collect()
}

fn signs_of_the_buttons(editor: &VideoEditor, row: &Transport) -> impl Iterator<Item = Sign> {
    let places = ENDINGS.into_iter().zip([row.copy.1, row.shrink.1, row.gif.1, row.save]);
    let scissors = [(Control::TakeOut, editor.layout().scissors_button())];
    let gaps = editor.gap_buttons().into_iter().map(|(index, area)| (Control::BringBack(index), area));

    places.chain(scissors).chain(gaps).map(|(control, area)| {
        let look = format!("{control:?} {} {}", editor.is_dim(control), editor.is_on_a_gap());

        Sign { look, area }
    })
}

fn signs_of_the_lanes(editor: &VideoEditor) -> impl Iterator<Item = Sign> {
    let lanes = editor.layout().lanes();
    let thumb = editor.lanes_thumb().map(|area| Sign { look: String::new(), area });

    let bars = editor.bars().into_iter().map(|bar| {
        let color = editor.montage().clips[bar.index].shape.color();

        Sign {
            look: format!("{} {} {color:?}", bar.name, editor.is_picked(bar.index)),
            area: bar.area,
        }
    });

    bars.chain(thumb).filter_map(move |sign| Some(Sign { area: sign.area.intersection(lanes)?, ..sign }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: i32, width: i32) -> Rect {
        Rect { left, top: 0, right: left + width, bottom: 20 }
    }

    fn marks(signs: &[(&str, Rect)], ends: &[i32]) -> PanelMarks {
        PanelMarks {
            signs: signs.iter().map(|(look, area)| Sign { look: (*look).into(), area: *area }).collect(),
            ends: ends.iter().map(|left| area(*left, 14)).collect(),
        }
    }

    #[test]
    fn a_sign_that_moved_or_changed_its_words_is_repainted_where_it_was_and_where_it_is() {
        let before = marks(&[("clock 0:01", area(0, 30)), ("bar", area(100, 40)), ("save", area(300, 90))], &[]);
        let now = marks(&[("clock 0:02", area(0, 30)), ("bar", area(105, 40)), ("save", area(300, 90))], &[]);

        assert_eq!(now.changed_since(&before), [area(0, 30), area(100, 40), area(0, 30), area(105, 40)]);
        assert_eq!(now.changed_since(&now), []);
    }

    #[test]
    fn a_pulled_end_repaints_what_is_between_its_two_places_and_a_new_gap_everything_from_end_to_end() {
        let before = marks(&[], &[0, 500]);

        assert_eq!(marks(&[], &[60, 500]).changed_since(&before), [area(0, 74)]);
        assert_eq!(marks(&[], &[0, 200, 300, 500]).changed_since(&before), [area(0, 514)]);
    }
}
