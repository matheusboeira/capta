import { translate } from "./language.js";

const CATEGORIES = {
  all: { pt: "Tudo", en: "All" },
  capture: { pt: "Captura", en: "Capture" },
  draw: { pt: "Desenho", en: "Drawing" },
  keep: { pt: "Fixar e copiar", en: "Pin and copy" },
  record: { pt: "Gravação", en: "Recording" },
  app: { pt: "O app", en: "The app" },
};

const RELEASES = [
  {
    version: "0.15.0",
    date: { pt: "23 de dezembro de 2026", en: "December 23, 2026" },
    changes: [
      {
        category: "app",
        text: {
          pt: "<b>As atualizações se instalam sozinhas</b> quando nenhuma janela do capta está aberta. A opção liga também para quem a tinha desligada, e pode ser desligada na aba Sobre.",
          en: "<b>Updates install by themselves</b> while no capta window is open. This turns on also where it was off, and can be turned off in the About tab.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>GIF da gravação</b> de até 1 minuto, no cartão da gravação e no editor, com o corte e os desenhos. Vai sem som.",
          en: "<b>GIF of a recording</b> up to 1 minute long, from its card and from the editor, with the cut and the drawings. It has no sound.",
        },
      },
      {
        category: "capture",
        text: {
          pt: "<b>QR code na área</b>: o capta mostra para onde vai o link, ou quem recebe o Pix e o valor, antes de você abrir ou copiar.",
          en: "<b>QR code in the area</b>: capta shows where the link goes, or the payee and value of a Pix, before you open or copy it.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Fundo da captura</b> com D, num pin ou numa captura com rolagem: cor ou degradê, margem, cantos, sombra e formato.",
          en: "<b>Capture background</b> with D, on a pin or a scrolling capture: a color or a gradient, margin, corners, shadow and format.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Qualquer cor nos desenhos</b>: misture, digite o código ou pegue da captura com o conta-gotas.",
          en: "<b>Draw in any color</b>: mix it, type its code or take it from the capture with the eyedropper.",
        },
      },
      {
        category: "capture",
        text: {
          pt: "<b>Telas com HDR</b> saem com as cores certas na captura e na gravação.",
          en: "<b>HDR screens</b> come out in the right colors, captured or recorded.",
        },
      },
    ],
  },
  {
    version: "0.14.0",
    date: { pt: "22 de dezembro de 2026", en: "December 22, 2026" },
    changes: [
      {
        category: "record",
        text: {
          pt: "<b>Editor de vídeo</b>: corte o início e o fim, desenhe por cima e escolha quando cada desenho aparece. A gravação original não muda.",
          en: "<b>Video editor</b>: cut the start and the end, draw on top and choose when each drawing shows. The original recording never changes.",
        },
      },
      {
        category: "record",
        text: {
          pt: '<b>Continuar uma edição</b>: "Editar vídeo…" na bandeja reabre um vídeo editado com o corte e os desenhos, enquanto a gravação original estiver no lugar.',
          en: '<b>Go on with an edit</b>: "Edit a video…" in the tray reopens an edited video with its cut and drawings, as long as the original recording is still in place.',
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Gravação com som</b> do computador e, se você ligar, do microfone.",
          en: "<b>Recordings have sound</b> from the computer and, if you turn it on, the microphone.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>15, 30 ou 60 quadros por segundo</b>, escolhidos no painel com a qualidade. Os 60 se mantêm em Full HD.",
          en: "<b>15, 30 or 60 frames a second</b>, chosen on the panel with the quality. 60 holds in full HD.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Ctrl+Shift+G grava de qualquer lugar</b>, começa depois de 3 segundos e para quando apertado de novo.",
          en: "<b>Ctrl+Shift+G records from anywhere</b>, starts after 3 seconds and stops when pressed again.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>O painel não sai do lugar</b>: Gravar, a contagem e Parar ficam no mesmo ponto, e apagar pede confirmação.",
          en: "<b>The panel holds still</b>: Record, the count and Stop share one spot, and deleting asks first.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Mudar os desenhos depois</b>: uma captura salva ou copiada abre de novo com cada desenho separado.",
          en: "<b>Change the drawings later</b>: a saved or copied capture opens again with each drawing separate.",
        },
      },
    ],
  },
  {
    version: "0.13.0",
    date: { pt: "21 de dezembro de 2026", en: "December 21, 2026" },
    changes: [
      {
        category: "draw",
        text: {
          pt: "<b>Shift desenha reto</b>: a caneta e o marca-texto seguem em 0°, 45° ou 90°, com uma guia e o ângulo ao lado.",
          en: "<b>Shift draws straight</b>: the pen and the highlighter keep to 0°, 45° or 90°, with a guide and the angle beside it.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Setas curvam</b> pela alça do meio e podem ter ponta nos dois lados.",
          en: "<b>Arrows bend</b> by the handle in the middle and can have a head at both ends.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Retângulos e elipses com fundo</b> da mesma cor, e retângulos com cantos arredondados.",
          en: "<b>Rectangles and ellipses take a fill</b> in their own color, and rectangles can have round corners.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Um passo numerado pode apontar</b>: arraste ao colocar, ou puxe o ponto laranja na borda.",
          en: "<b>A numbered step can point</b>: drag while placing it, or pull the orange dot on its edge.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>O marca-texto aparece em telas escuras</b> e deixa o texto legível nos dois casos.",
          en: "<b>The highlighter shows on dark screens</b> and keeps the text readable either way.",
        },
      },
    ],
  },
];

const filters = document.querySelector("#news-filters");

let shownCategory = "all";

const filterHtml = ([category, name]) =>
  `<button type="button" data-category="${category}" aria-pressed="${category === shownCategory}">${translate(name)}</button>`;

const changeHtml = ({ category, text }) => `
  <li>
    <span class="category">${translate(CATEGORIES[category])}</span>
    <span>${translate(text)}</span>
  </li>`;

const releaseHtml = ({ version, date, changes }) => `
  <div class="release">
    <div>
      <h3>${version}</h3>
      <p class="date">${translate(date)}</p>
    </div>
    <ul>${changes.map(changeHtml).join("")}</ul>
  </div>`;

export function drawNews() {
  const isShown = ({ category }) => shownCategory === "all" || category === shownCategory;
  const releases = RELEASES.map((release) => ({ ...release, changes: release.changes.filter(isShown) }));

  filters.innerHTML = Object.entries(CATEGORIES).map(filterHtml).join("");
  document.querySelector("#releases").innerHTML = releases
    .filter(({ changes }) => changes.length > 0)
    .map(releaseHtml)
    .join("");
}

filters.addEventListener("click", (event) => {
  const button = event.target.closest("button");

  if (button) {
    shownCategory = button.dataset.category;
    drawNews();
  }
});
