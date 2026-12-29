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
    version: "0.16.1",
    date: { pt: "29 de dezembro de 2026", en: "December 29, 2026" },
    changes: [
      {
        category: "record",
        text: {
          pt: "<b>Cortar pedaços do meio de um vídeo</b>: a tesoura ou K marcam o pedaço, e um clique traz ele de volta.",
          en: "<b>Cut pieces out of the middle of a video</b>: the scissors or K mark the piece, and a click brings it back.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Gravação interrompida volta sozinha</b>, menos cerca do último meio segundo. Em H.265 não dá para trazer de volta.",
          en: "<b>An interrupted recording comes back</b>, short of about the last half second. One in H.265 cannot come back.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Últimas 5 gravações na bandeja</b>: um clique traz o cartão de volta, para editar, comprimir, fazer GIF ou arrastar.",
          en: "<b>The last 5 recordings in the tray</b>: a click brings the card back, to edit, compress, make a GIF or drag.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Nível do microfone no painel</b>, com um aviso quando ele passa 5 segundos sem som nenhum.",
          en: "<b>The microphone's level on the panel</b>, with a notice after 5 seconds with no sound at all.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Ctrl+Alt+G pausa e retoma</b> a gravação. Dá para trocar nas configurações.",
          en: "<b>Ctrl+Alt+G pauses and resumes</b> the recording. You can change it in the settings.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Linha, elipse e desfoque no editor de vídeo</b>, e as teclas , e . para andar um quadro por vez.",
          en: "<b>Lines, ellipses and blur in the video editor</b>, and the keys , and . to move one frame at a time.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Comprimir direto do editor</b>, já com o corte e os desenhos. A dica do botão diz o tamanho aproximado.",
          en: "<b>Compress from the editor</b>, with the cut and the drawings in it. The button's tip says about how large it will be.",
        },
      },
      {
        category: "keep",
        text: {
          pt: "<b>A busca nas Capturas acha mais</b>, porque agora lê com o leitor do capta. Ler 50 capturas leva uns 15 segundos.",
          en: "<b>The search in Captures finds more</b>, now that it reads with capta's own reader. Reading 50 captures takes about 15 seconds.",
        },
      },
      {
        category: "app",
        text: {
          pt: "<b>Sombra mais leve nos painéis</b>, e igual em qualquer zoom da tela.",
          en: "<b>A lighter shadow on the panels</b>, the same at every zoom of the screen.",
        },
      },
      {
        category: "app",
        text: {
          pt: "<b>Mostrar um arquivo na pasta</b> não fecha mais o capta.",
          en: "<b>Showing a file in its folder</b> no longer closes capta.",
        },
      },
    ],
  },
  {
    version: "0.16.0",
    date: { pt: "25 de dezembro de 2026", en: "December 25, 2026" },
    changes: [
      {
        category: "keep",
        text: {
          pt: "<b>Copiar o texto erra muito menos</b>: o capta baixa um leitor próprio (9 MB) e lê com ele no seu computador. Chinês, japonês, coreano, russo, grego, tailandês e árabe são extras, na aba Texto.",
          en: "<b>Copy the text makes far fewer mistakes</b>: capta downloads a reader of its own (9 MB) and reads with it on your computer. Chinese, Japanese, Korean, Russian, Greek, Thai and Arabic are extras, in the Text tab.",
        },
      },
      {
        category: "keep",
        text: {
          pt: "<b>Ver o texto antes de copiar</b>: a captura fica aberta, e um cartão ao lado da área mostra o que foi lido.",
          en: "<b>See the text before copying it</b>: the capture stays open, and a card beside the area shows what was read.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Procurar dados só quando você pede</b>: no Pixelar, um botão procura CPF, telefone, cartão e e-mail e diz quantos achou. Confira sempre antes de enviar.",
          en: "<b>Personal data is searched for only when you ask</b>: in Pixelate, a button looks for CPF numbers, phones, cards and e-mails and says how many it found. Always check before you send.",
        },
      },
      {
        category: "draw",
        text: {
          pt: "<b>Clicar fora de um texto só termina o texto</b>, sem criar outro. Ctrl+clique já cria o próximo.",
          en: "<b>A click away from a text only ends it</b>, with no new one there. Ctrl+click places the next at once.",
        },
      },
      {
        category: "app",
        text: {
          pt: '<b>Janelas redesenhadas</b>, nos mesmos tons da barra da captura, com "Salvar e fechar" quando algo não foi salvo.',
          en: '<b>Redesigned windows</b>, in the same grays as the bar of a capture, with "Save and close" when something is unsaved.',
        },
      },
      {
        category: "capture",
        text: {
          pt: "<b>Lupa nova sob o ponteiro</b>: com mira, a cor ao lado do código e a posição embaixo.",
          en: "<b>A new magnifier under the pointer</b>: with a crosshair, the color beside its code and the position below.",
        },
      },
      {
        category: "keep",
        text: {
          pt: "<b>Pin com os botões do lado de fora</b>, para não cobrir a imagem.",
          en: "<b>The buttons of a pin stand outside it</b>, so they no longer cover the picture.",
        },
      },
      {
        category: "keep",
        text: {
          pt: "<b>Desfazer ao apagar uma captura</b>, por 6 segundos, na janela Capturas.",
          en: "<b>Undo after deleting a capture</b>, for 6 seconds, in the Captures window.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Qualquer cor no editor de vídeo</b>: misture, digite o código ou pegue da imagem.",
          en: "<b>Any color in the video editor</b>: mix it, type its code or take it from the picture.",
        },
      },
      {
        category: "record",
        text: {
          pt: "<b>Clique no ícone vermelho da bandeja</b> para parar a gravação e salvar.",
          en: "<b>Click the red tray icon</b> to stop the recording and save it.",
        },
      },
    ],
  },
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
