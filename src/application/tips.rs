use crate::domain::{
    shapes::{Backing, Stroke, Tool},
    texts::Texts,
    toolbar::{Button, others_like},
};

pub fn tip_text(button: Button, texts: &Texts) -> &'static str {
    match button {
        Button::Tool(tool) | Button::Variant(tool) => tool_tip(tool, texts),
        Button::Backing(Backing::Outline) => texts.outline,
        Button::Backing(_) => texts.backing,
        Button::Extra(extra) => texts.extras[extra as usize],
        Button::Color(index) => texts.colors.get(index).copied().unwrap_or_default(),
        Button::AnyColor => texts.any_color,
        Button::Size(index) => texts.sizes.get(index).copied().unwrap_or_default(),
        Button::Zoom(index) => texts.zooms.get(index).copied().unwrap_or_default(),
        Button::Round(is_round) => texts.glasses[usize::from(is_round)],
        Button::FindData => texts.private_data.find,
        Button::HideData => texts.hide_one,
        Button::Backdrop => texts.backdrop,
        Button::Join => texts.join.tool,
        Button::Seam(seam) => texts.strip.seams[seam as usize],
        Button::Duplicate => texts.duplicate,
        Button::Delete => texts.delete,
        Button::Undo => texts.undo,
        Button::Redo => texts.redo,
        Button::Copy => texts.copy,
        Button::CopyText => texts.copy_text,
        Button::Save => texts.save,
        Button::Pin => texts.pin,
        Button::Scroll => texts.scroll_page,
        Button::Record => texts.record,
        Button::Close => texts.close,
        Button::ExactSize => texts.exact_size,
        Button::AreaLock(false) => texts.lock_area,
        Button::AreaLock(true) => texts.unlock_area,
    }
}

pub fn blocked_tip(button: Button, texts: &Texts) -> &'static str {
    match button {
        Button::Scroll => texts.scroll_blocked,
        Button::Record => texts.record_blocked,
        _ => tip_text(button, texts),
    }
}

pub fn tool_tip(tool: Tool, texts: &Texts) -> &'static str {
    match tool {
        Tool::Stroke(Stroke::Pen) => texts.pen,
        Tool::Stroke(Stroke::Line) => texts.line,
        Tool::Stroke(Stroke::Arrow) => texts.arrow,
        Tool::Stroke(Stroke::Rectangle) => texts.rectangle,
        Tool::Stroke(Stroke::Ellipse) => texts.ellipse,
        Tool::Stroke(Stroke::Marker) => texts.marker,
        Tool::Stroke(Stroke::Pixelate) => texts.pixelate,
        Tool::Stroke(Stroke::Spotlight) => texts.spotlight,
        Tool::Stroke(Stroke::Blur) => texts.blur,
        Tool::Stroke(Stroke::Magnifier) => texts.magnifier,
        Tool::Text => texts.text,
        Tool::Badge => texts.badge,
        Tool::Measure => texts.measures,
        Tool::Select => texts.select,
        Tool::Strip => texts.strip.tool,
    }
}

pub fn with_shift_hint(tip: &str, button: Button, texts: &Texts) -> String {
    let (Button::Tool(tool) | Button::Variant(tool)) = button else {
        return tip.to_owned();
    };

    shift_hint(tool, texts).map_or_else(|| tip.to_owned(), |hint| format!("{tip} · {hint}"))
}

pub fn with_others_like(tip: &str, tool: Tool, texts: &Texts) -> Option<String> {
    let names: Vec<&str> = others_like(tool).map(|other| name_and_key(tool_tip(other, texts)).0).collect();
    let (last, first) = names.split_last()?;
    let [also, and] = texts.also;

    let listed = match first {
        [] => (*last).to_owned(),
        first => format!("{} {and} {last}", first.join(", ")),
    };

    Some(format!("{tip} · {also} {listed}"))
}

fn shift_hint(tool: Tool, texts: &Texts) -> Option<&'static str> {
    match tool {
        Tool::Stroke(Stroke::Pen | Stroke::Line | Stroke::Arrow | Stroke::Marker) => Some(texts.shift_straight),
        Tool::Stroke(Stroke::Rectangle | Stroke::Pixelate | Stroke::Spotlight | Stroke::Blur | Stroke::Magnifier) => {
            Some(texts.shift_square)
        }
        Tool::Stroke(Stroke::Ellipse) => Some(texts.shift_circle),
        Tool::Text | Tool::Badge | Tool::Measure | Tool::Select | Tool::Strip => None,
    }
}

pub fn name_and_key(tip: &'static str) -> (&'static str, Option<&'static str>) {
    let parts = tip.strip_suffix(')').and_then(|tip| tip.split_once(" ("));

    parts.map_or((tip, None), |(name, key)| (name, Some(key)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::{ENGLISH, PORTUGUESE};

    #[test]
    fn tips_follow_the_language() {
        let pen = Button::Tool(Tool::Stroke(Stroke::Pen));

        assert_eq!(tip_text(pen, &PORTUGUESE), "Caneta (P)");
        assert_eq!(tip_text(pen, &ENGLISH), "Pen (P)");
        assert_eq!(tip_text(Button::Size(2), &PORTUGUESE), "Grossa");
        assert_eq!(tip_text(Button::Color(3), &ENGLISH), "Blue");
        assert_eq!(tip_text(Button::Color(4), &PORTUGUESE), "Roxo");
    }

    #[test]
    fn the_tip_of_a_drawing_tool_says_what_shift_does() {
        let marker = Button::Tool(Tool::Stroke(Stroke::Marker));
        let ellipse = Button::Variant(Tool::Stroke(Stroke::Ellipse));

        assert_eq!(
            with_shift_hint(tip_text(marker, &PORTUGUESE), marker, &PORTUGUESE),
            "Marca-texto (M) · Shift deixa reto"
        );

        assert_eq!(
            with_shift_hint(tip_text(ellipse, &ENGLISH), ellipse, &ENGLISH),
            "Ellipse (E) · Shift makes a circle"
        );

        assert_eq!(with_shift_hint("Desfazer (Ctrl+Z)", Button::Undo, &PORTUGUESE), "Desfazer (Ctrl+Z)");
        assert_eq!(with_shift_hint("Texto (T)", Button::Tool(Tool::Text), &PORTUGUESE), "Texto (T)");
    }

    #[test]
    fn the_tip_of_a_family_in_an_editor_names_the_others_of_it() {
        let [pixelate, arrow] = [Stroke::Pixelate, Stroke::Arrow].map(Tool::Stroke);
        let of = |tool, texts| with_others_like(tool_tip(tool, texts), tool, texts);

        assert_eq!(of(pixelate, &PORTUGUESE).unwrap(), "Pixelar (X) · também Destacar, Desfocar e Lupa");
        assert_eq!(of(arrow, &ENGLISH).unwrap(), "Arrow (A) · also Line");
        assert_eq!(of(Tool::Text, &PORTUGUESE), None);
    }

    #[test]
    fn a_tip_splits_into_the_name_and_the_key_of_its_button() {
        assert_eq!(name_and_key(PORTUGUESE.marker), ("Marca-texto", Some("M")));
        assert_eq!(name_and_key(ENGLISH.copy), ("Copy", Some("Ctrl+C")));
        assert_eq!(name_and_key(PORTUGUESE.colors[0]), ("Vermelho", None));
    }
}
