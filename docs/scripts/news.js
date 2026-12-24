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
    version: "0.15.2",
    date: { pt: "24 de dezembro de 2026", en: "December 24, 2026" },
    changes: [
      {
        category: "draw",
        text: {
          pt: "<b>Juntar capturas</b> com J, num pin ou numa captura com rolagem: lado a lado, uma embaixo da outra ou em grade, com o espaço que você quiser.",
          en: "<b>Join captures</b> with J, on a pin or a scrolling capture: side by side, one below the other or in a grid, with the space you choose.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Tirar uma faixa</b> com K: some um pedaço do meio da captura e o resto se junta, com a emenda limpa, rasgada ou tracejada.",
          en: "<b>Take out a strip</b> with K: a piece of the middle goes and the rest closes up, with a clean, torn or dashed seam.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Desfoque e lupa mais leves</b>: numa captura em full HD, cada movimento de um desfoque grande leva 12 ms, antes 50.",
          en: "<b>Lighter blur and magnifier</b>: on a full HD capture, each move of a large blur takes 12 ms, down from 50.",
        },
      },
      {
        category: "app",
        text: {
          pt: "<b>Aviso de todos os atalhos já em uso</b> quando o capta abre. Um clique leva aos Atalhos, para trocar.",
          en: "<b>Every hotkey already in use is named</b> when capta starts. A click opens the Hotkeys tab to change it.",
        },
      },
      {
        category: "app",
        text: {
          pt: "<b>O instalador espera por você</b>: com desenhos não salvos, ele pede para o capta sair em vez de fechar.",
          en: "<b>The installer waits for you</b>: with unsaved drawings, it asks capta to leave instead of closing it.",
        },
      },
      {
        category: "keep",
        text: {
          pt: "<b>Fechar um pin com o menu aberto</b> não derruba mais o capta.",
          en: "<b>Closing a pin with its menu open</b> no longer crashes capta.",
        },
      },
    ],
  },
  {
    version: "0.15.1",
    date: { pt: "23 de dezembro de 2026", en: "December 23, 2026" },
    changes: [
      {
        category: "draw",
        text: {
          pt: "<b>Texto que se corrige no meio</b>: clique onde faltou uma letra, marque, copie e cole. Ctrl+Z volta uma palavra por vez.",
          en: "<b>Text you can fix in the middle</b>: click where a letter is missing, mark, copy and paste. Ctrl+Z takes back a word at a time.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Frase longa quebra sozinha</b> antes da borda da área, e o texto muda de lugar pela borda tracejada, ainda aberto.",
          en: "<b>A long text wraps by itself</b> before the edge of the area, and its dashed border moves it while you type.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Contorno nas letras</b>, para ler o texto em cima de uma foto sem tampar a foto.",
          en: "<b>Outlined letters</b>, to read a text over a photo without covering it.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Emoji coloridos</b> no texto. Tom de pele, famílias e bandeiras ainda não.",
          en: "<b>Emoji in color</b> in a text. Skin tones, families and flags not yet.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Lupa</b> com Z: amplia um detalhe 2, 3 ou 4 vezes ao lado dele. O que foi pixelado continua pixelado nela.",
          en: "<b>Magnifier</b> with Z: shows a detail 2, 3 or 4 times larger beside it. What was pixelated stays pixelated in it.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>A barra mostra a espessura</b> do desenho escolhido, e não a última usada.",
          en: "<b>The bar shows the thickness</b> of the drawing you pick, not the one used last.",
        },
      },
    ],
  },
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
