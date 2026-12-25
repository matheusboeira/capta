const named = (pt, en, key = "") => ({ pt, en, key });

export const TOOLS = {
  select: named("Selecionar anotações", "Select annotations", "V"),
  pen: named("Caneta", "Pen", "P"),
  line: named("Linha", "Line", "L"),
  arrow: named("Seta", "Arrow", "A"),
  rectangle: named("Retângulo", "Rectangle", "R"),
  ellipse: named("Elipse", "Ellipse", "E"),
  marker: named("Marca-texto", "Highlighter", "M"),
  text: named("Texto", "Text", "T"),
  badge: named("Numerar", "Numbered steps", "N"),
  pixelate: named("Pixelar", "Pixelate", "X"),
  spotlight: named("Destacar", "Spotlight", "S"),
  blur: named("Desfocar", "Blur", "B"),
};

export const COLOR_NAMES = [
  named("Vermelho", "Red"),
  named("Amarelo", "Yellow"),
  named("Verde", "Green"),
  named("Azul", "Blue"),
  named("Roxo", "Purple"),
  named("Branco", "White"),
  named("Preto", "Black"),
];

export const SIZE_NAMES = [named("Fina", "Thin"), named("Média", "Medium"), named("Grossa", "Thick")];

export const ACTIONS = {
  undo: named("Desfazer", "Undo", "Ctrl+Z"),
  redo: named("Refazer", "Redo", "Ctrl+Y"),
  record: named("Gravar a tela", "Record the screen", "G"),
  recordUnavailable: named("Gravar a tela (só antes de desenhar)", "Record the screen (only before drawing)"),
  scroll: named("Rolar a página", "Scroll the page"),
  scrollUnavailable: named("Rolar a página (só antes de desenhar)", "Scroll the page (only before drawing)"),
  copyText: named("Copiar o texto", "Copy the text", "Ctrl+Shift+C"),
  pin: named("Fixar na tela", "Pin to the screen", "F"),
  save: named("Salvar", "Save", "Ctrl+S"),
  copy: named("Copiar", "Copy", "Ctrl+C"),
  close: named("Fechar", "Close", "Esc"),
  background: named("Fundo no texto", "Text background"),
  delete: named("Apagar", "Delete", "Del"),
  findDetails: named("Procurar dados", "Find details"),
  hideDetails: named("Esconder os dados", "Hide the details"),
  lock: named("Travar a área (não move nem redimensiona)", "Lock the area (no moving or resizing)"),
  unlock: named("Destravar a área", "Unlock the area"),
  exactSize: named("Tamanho exato e proporção", "Exact size and ratio"),
  draw: named("Desenhar", "Draw"),
};

export const SIZE_PANEL = {
  width: named("Largura", "Width"),
  height: named("Altura", "Height"),
  apply: named("Aplicar", "Apply"),
  ratio: named("Proporção, liga largura e altura", "Ratio, ties width and height"),
  free: named("Livre", "Free"),
  presets: named("Tamanhos prontos", "Common sizes"),
};

export const HINTS = {
  picking: named(
    "Arraste uma área ou clique num elemento aceso · Esc sai",
    "Drag an area or click a lit element · Esc leaves",
  ),
  editing: named(
    "Escolha uma ferramenta na barra · Enter copia · F fixa",
    "Pick a tool on the bar · Enter copies · F pins",
  ),
};

export const NOTICES = {
  copied: named("Copiada", "Copied"),
  textCopied: named("Texto copiado", "Text copied"),
  foundNone: named(
    "Nenhum dado sensível encontrado. Confira antes de enviar.",
    "No sensitive details found. Check before you send.",
  ),
  foundOne: named(
    "1 dado sensível encontrado. Confira se falta algum.",
    "1 sensitive detail found. Check if any is missing.",
  ),
  found: named(
    "{} dados sensíveis encontrados. Confira se falta algum.",
    "{} sensitive details found. Check if any is missing.",
  ),
  noText: named("Nenhum texto nesta área", "No text in this area"),
  saved: named(
    "PNG baixado · no app vai para Imagens\\Capturas de tela",
    "PNG downloaded · the app saves to Pictures\\Screenshots",
  ),
  appOnly: named("Isso só no app de verdade", "That one is in the real app only"),
};
