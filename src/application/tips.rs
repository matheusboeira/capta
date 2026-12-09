use crate::domain::{
    shapes::{PALETTE, Stroke, Tool},
    toolbar::Button,
};

const COLOR_NAMES: [&str; PALETTE.len()] = ["Vermelho", "Amarelo", "Verde", "Azul", "Branco", "Preto"];

pub fn tip_text(button: Button) -> &'static str {
    match button {
        Button::Tool(Tool::Stroke(Stroke::Pen)) => "Caneta",
        Button::Tool(Tool::Stroke(Stroke::Line)) => "Linha",
        Button::Tool(Tool::Stroke(Stroke::Arrow)) => "Seta",
        Button::Tool(Tool::Stroke(Stroke::Rectangle)) => "Retângulo",
        Button::Tool(Tool::Stroke(Stroke::Marker)) => "Marca-texto",
        Button::Tool(Tool::Stroke(Stroke::Pixelate)) => "Pixelar",
        Button::Tool(Tool::Text) => "Texto",
        Button::Color(index) => COLOR_NAMES.get(index).copied().unwrap_or_default(),
        Button::Undo => "Desfazer (Ctrl+Z)",
        Button::Redo => "Refazer (Ctrl+Y)",
        Button::Copy => "Copiar (Ctrl+C)",
        Button::Save => "Salvar (Ctrl+S)",
        Button::Close => "Fechar (Esc)",
    }
}
