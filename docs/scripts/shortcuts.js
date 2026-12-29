import { translate } from "./language.js";

const SHORTCUTS = [
  { keys: "Ctrl+Shift+S", action: { pt: "Capturar uma área", en: "Capture an area" } },
  {
    keys: "Ctrl+Shift+A",
    action: { pt: "Capturar o monitor inteiro sob o ponteiro", en: "Capture the whole monitor under the pointer" },
  },
  { keys: "Ctrl+Shift+W", action: { pt: "Capturar a janela ativa", en: "Capture the active window" } },
  {
    keys: "Ctrl+Shift+G",
    action: {
      pt: "Escolher uma área para gravar, depois começar e parar o vídeo",
      en: "Pick an area to record, then start and stop the video",
    },
  },
  { keys: "Ctrl+Alt+G", action: { pt: "Pausar e retomar a gravação", en: "Pause and resume the recording" } },
  {
    keys: { pt: "Clique", en: "Click" },
    action: { pt: "Pegar a janela ou o elemento aceso", en: "Take the lit window or element" },
  },
  {
    keys: "Alt",
    action: {
      pt: "Medir o elemento aceso e as distâncias em volta",
      en: "Measure the lit element and the gaps around it",
    },
  },
  {
    keys: { pt: "Ctrl ao arrastar", en: "Ctrl while dragging" },
    action: { pt: "Grudar os lados da área nas bordas próximas", en: "Stick the area's sides to nearby edges" },
    presses: ["Control"],
  },
  { keys: "Enter", action: { pt: "Copiar", en: "Copy" } },
  { keys: "Ctrl+C", action: { pt: "Copiar", en: "Copy" } },
  { keys: "Ctrl+S", action: { pt: "Salvar", en: "Save" } },
  { keys: "Ctrl+Shift+C", action: { pt: "Copiar o texto da área", en: "Copy the text in the area" } },
  { keys: "F", action: { pt: "Fixar na tela", en: "Pin to the screen" } },
  { keys: "G", action: { pt: "Gravar a área em vídeo", en: "Record the area as a video" } },
  { keys: "U", action: { pt: "Área anterior, entre as últimas 10", en: "Older of the last 10 areas" } },
  { keys: "Shift+U", action: { pt: "Área seguinte, entre as últimas 10", en: "Newer of the last 10 areas" } },
  {
    keys: "C",
    action: {
      pt: "Copiar a cor sob o ponteiro (HEX, RGB ou HSL)",
      en: "Copy the color under the pointer (HEX, RGB or HSL)",
    },
  },
  { keys: "Ctrl+Z", action: { pt: "Desfazer", en: "Undo" } },
  { keys: "Ctrl+Y", action: { pt: "Refazer", en: "Redo" } },
  {
    keys: { pt: "Setas", en: "Arrows" },
    action: { pt: "Mover 1 pixel", en: "Move by 1 pixel" },
    presses: ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"],
  },
  {
    keys: { pt: "Shift+setas", en: "Shift+arrows" },
    action: { pt: "Redimensionar 1 pixel", en: "Resize by 1 pixel" },
    presses: ["Shift+ArrowLeft", "Shift+ArrowRight", "Shift+ArrowUp", "Shift+ArrowDown"],
  },
  { keys: "P", action: { pt: "Caneta", en: "Pen" } },
  { keys: "L", action: { pt: "Linha", en: "Line" } },
  { keys: "A", action: { pt: "Seta", en: "Arrow" } },
  { keys: "R", action: { pt: "Retângulo", en: "Rectangle" } },
  { keys: "E", action: { pt: "Elipse", en: "Ellipse" } },
  { keys: "M", action: { pt: "Marca-texto", en: "Highlighter" } },
  { keys: "T", action: { pt: "Texto", en: "Text" } },
  { keys: "N", action: { pt: "Passos numerados", en: "Numbered steps" } },
  { keys: "X", action: { pt: "Pixelar", en: "Pixelate" } },
  { keys: "S", action: { pt: "Destacar", en: "Spotlight" } },
  { keys: "B", action: { pt: "Desfocar", en: "Blur" } },
  { keys: "Z", action: { pt: "Ampliar um detalhe", en: "Magnify a detail" } },
  {
    keys: { pt: "Shift ao desenhar", en: "Shift while drawing" },
    action: {
      pt: "Reto em 0°, 45° ou 90°, quadrado ou redondo",
      en: "Straight at 0°, 45° or 90°, square or round",
    },
    presses: ["Shift"],
  },
  {
    keys: "D",
    action: { pt: "Fundo de um pin ou captura com rolagem", en: "Background of a pin or scrolling capture" },
  },
  {
    keys: "J",
    action: { pt: "Juntar capturas num pin ou captura com rolagem", en: "Join captures on a pin or scrolling capture" },
  },
  {
    keys: "K",
    action: { pt: "Tirar uma faixa de um pin ou captura com rolagem", en: "Take a strip out of a pin or scrolling capture" },
  },
  {
    keys: "V",
    action: { pt: "Selecionar desenhos: caixa ou Shift+clique", en: "Select drawings: a box or Shift+click" },
  },
  {
    keys: { pt: "Ctrl+A com V", en: "Ctrl+A with V" },
    action: { pt: "Selecionar todos os desenhos", en: "Select every drawing" },
    presses: ["Ctrl+A"],
  },
  {
    keys: { pt: "Ctrl+D com V", en: "Ctrl+D with V" },
    action: { pt: "Duplicar os desenhos escolhidos", en: "Duplicate the selected drawings" },
    presses: ["Ctrl+D"],
  },
  {
    keys: { pt: "Roda do mouse", en: "Mouse wheel" },
    action: {
      pt: "Espessura do desenho, ou o que está em volta de um elemento aceso",
      en: "Thickness of the drawing, or the parent of a lit element",
    },
  },
  {
    keys: { pt: "Ctrl+roda", en: "Ctrl+wheel" },
    action: {
      pt: "Zoom num pin ou captura com rolagem, até 400%",
      en: "Zoom a pin or a scrolling capture, up to 400%",
    },
  },
  {
    keys: { pt: "Ctrl+V num pin", en: "Ctrl+V on a pin" },
    action: { pt: "Fixar também a imagem copiada", en: "Pin the copied image too" },
    presses: ["Ctrl+V"],
  },
  {
    keys: { pt: "Duplo clique num texto", en: "Double click a text" },
    action: { pt: "Editar o texto", en: "Edit it" },
  },
  {
    keys: "Esc",
    action: { pt: "Largar a forma ou a ferramenta, depois cancelar", en: "Drop the shape or tool, then cancel" },
    presses: ["Escape"],
  },
  {
    keys: { pt: "Clique direito", en: "Right click" },
    action: {
      pt: "Como Esc, mas limpa a área antes de cancelar",
      en: "Same as Esc, but clears the area before it cancels",
    },
  },
];

const TEXTS = {
  placeholder: { pt: "Ex.: salvar, seta, Ctrl+S", en: "E.g. save, arrow, Ctrl+S" },
  noMatch: { pt: "Nenhum atalho com isso.", en: "No shortcut matches." },
  doesNothing: { pt: "não faz nada no capta", en: "does nothing in capta" },
};

const search = document.querySelector("#shortcut-search");
const list = document.querySelector("#shortcuts");
const tester = document.querySelector("#key-tester");
const answer = document.querySelector("#key-answer");

const nameOf = ({ keys }) => (typeof keys === "string" ? keys : translate(keys));
const pressesOf = ({ keys, presses }) => presses ?? [keys];

const keysHtml = (keys) =>
  keys
    .split("+")
    .map((key) => `<kbd>${key}</kbd>`)
    .join(" ");

const shortcutHtml = (shortcut) => `
  <div class="shortcut" data-index="${SHORTCUTS.indexOf(shortcut)}">
    <div class="keys">${keysHtml(nameOf(shortcut))}</div>
    <div>${translate(shortcut.action)}</div>
  </div>`;

export function drawShortcuts() {
  const wanted = search.value.trim().toLowerCase();
  const found = SHORTCUTS.filter((shortcut) =>
    `${nameOf(shortcut)} ${translate(shortcut.action)}`.toLowerCase().includes(wanted),
  );

  search.placeholder = translate(TEXTS.placeholder);
  list.innerHTML = found.map(shortcutHtml).join("") || `<p class="empty">${translate(TEXTS.noMatch)}</p>`;
}

function pressedKeys(event) {
  const key = event.key.length === 1 ? event.key.toUpperCase() : event.key;
  const isControl = event.ctrlKey && event.key !== "Control";
  const isShift = event.shiftKey && event.key !== "Shift";

  return [isControl && "Ctrl", isShift && "Shift", key].filter(Boolean).join("+");
}

function light(shortcut) {
  const row = list.querySelector(`[data-index="${SHORTCUTS.indexOf(shortcut)}"]`);
  row.classList.add("lit");
  list.scrollTop = row.offsetTop - list.offsetTop - list.clientHeight / 2;
}

function testKey(event) {
  const isHalfPressed = event.key === "Meta" || (event.key === "Shift" && event.ctrlKey);

  if (event.key === "Tab" || isHalfPressed) {
    return;
  }

  event.preventDefault();

  const pressed = pressedKeys(event);
  const shortcut = SHORTCUTS.find((candidate) => pressesOf(candidate).includes(pressed));

  if (!shortcut) {
    answer.innerHTML = `${keysHtml(pressed)} <span class="unknown">${translate(TEXTS.doesNothing)}</span>`;
    return;
  }

  answer.innerHTML = `${keysHtml(nameOf(shortcut))} ${translate(shortcut.action)}`;
  search.value = "";
  drawShortcuts();
  light(shortcut);
}

search.addEventListener("input", drawShortcuts);
tester.addEventListener("keydown", testKey);
