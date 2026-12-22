import { translate } from "./language.js";

const CATEGORIES = {
  all: { pt: "Tudo", en: "All" },
  capture: { pt: "Captura", en: "Capture" },
  draw: { pt: "Desenho", en: "Drawing" },
  keep: { pt: "Fixar e copiar", en: "Pin and copy" },
  record: { pt: "Gravação", en: "Recording" },
};

const RELEASES = [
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
  {
    version: "0.12.0",
    date: { pt: "20 de dezembro de 2026", en: "December 20, 2026" },
    changes: [
      {
        category: "record",
        text: {
          pt: "<b>Gravar a área em MP4</b> com G: painel com pausa, cadeado e cronômetro, que se apaga a 35% longe do ponteiro.",
          en: "<b>Record the area as MP4</b> with G: a panel with pause, lock and a clock, which fades to 35% away from the pointer.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Comprimir para enviar</b>: uma cópia menor ao lado do original, de 10% a 90% do tamanho, com progresso e Cancelar.",
          en: "<b>Shrink to send</b>: a smaller copy beside the original, 10% to 90% of its size, with progress and Cancel.",
        },
      },
      {
        category: "capture",
        text: {
          pt: "<b>Rolagem Automática e Manual</b>, para cima ou para baixo, com miniatura de 104 px ao lado da área.",
          en: "<b>Automatic and Manual scrolling</b>, up or down, with a 104 px thumbnail beside the area.",
        },
      },
      {
        category: "capture",
        text: {
          pt: "<b>Tamanho exato e proporção</b> pelo ▾ ao lado do tamanho, e um <b>cadeado</b> que segura a área.",
          en: "<b>Exact size and ratio</b> from the ▾ beside the size, and a <b>lock</b> that holds the area.",
        },
      },
      {
        category: "capture",
        text: {
          pt: "<b>Ímã com Ctrl</b>: os lados da área grudam em bordas de caixas e janelas a até 6 px.",
          en: "<b>Magnet with Ctrl</b>: the area's sides stick to box and window edges within 6 px.",
        },
      },
      {
        category: "keep",
        text: {
          pt: "<b>Fixar uma imagem copiada</b> ou um arquivo do disco, pela bandeja. Ctrl+V num pin fixa outra.",
          en: "<b>Pin a copied image</b> or a file from disk, from the tray. Ctrl+V on a pin pins another.",
        },
      },
      {
        category: "keep",
        text: {
          pt: "<b>Copiar com moldura</b>: 48 px de margem transparente, cantos de 12 px e sombra suave.",
          en: "<b>Copy with a frame</b>: 48 clear pixels around it, 12 px corners and a soft shadow.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Arrastar um grupo de desenhos ficou liso</b>: o contorno de cada um some enquanto o grupo anda.",
          en: "<b>Dragging a group of drawings stays smooth</b>: each drawing's outline hides while the group moves.",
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
