import { ILLUSTRATIONS } from "./illustrations.js";
import { bilingual } from "./language.js";

const FEATURES = [
  {
    illustration: "capture",
    title: { pt: "Pegue o que está sob o ponteiro", en: "Take what is under the pointer" },
    about: {
      pt: "A tela congela enquanto você escolhe. Arraste uma área ou clique na janela, botão ou texto que acende. Alt mostra o tamanho e as distâncias.",
      en: "The screen freezes while you pick. Drag an area, or click the window, button or text that lights up. Alt shows its size and distances.",
    },
  },
  {
    illustration: "draw",
    title: { pt: "Uma barra, sem menus", en: "One bar, no menus" },
    about: {
      pt: "Cada ferramenta tem 7 cores prontas, qualquer outra que você misturar e 3 espessuras, e lembra a sua escolha na próxima captura. Os passos numerados se renumeram sozinhos.",
      en: "Each tool has 7 ready colors, any other you mix and 3 sizes, and keeps your choice for the next capture. Numbered steps renumber themselves.",
    },
  },
  {
    illustration: "bend",
    title: { pt: "Setas que curvam, passos que apontam", en: "Arrows that bend, steps that point" },
    about: {
      pt: "Puxe o meio da seta para curvar, ou ligue uma ponta em cada lado. Arraste um passo numerado para apontar. Retângulos e elipses aceitam fundo.",
      en: "Pull the middle of an arrow to bend it, or give it a head at each end. Drag a numbered step to make it point. Rectangles and ellipses take a fill.",
    },
  },
  {
    illustration: "hide",
    title: { pt: "Esconda dados antes de enviar", en: "Hide data before you send" },
    about: {
      pt: 'No Pixelar, "Procurar dados" contorna e-mail, telefone, cartão e CPF. Um clique esconde cada um, ou todos de uma vez. Pode faltar algum: confira antes de enviar.',
      en: 'In Pixelate, "Find details" outlines e-mails, phones, cards and CPF numbers. One click hides each, or all at once. It can miss some: check before you send.',
    },
  },
  {
    illustration: "pin",
    title: { pt: "Fixe na tela e copie o texto", en: "Pin it and copy its text" },
    about: {
      pt: "F deixa a captura por cima das janelas, com zoom até 400%. Ctrl+Shift+C lê o texto da área e mostra antes de copiar. O histórico guarda as últimas 50.",
      en: "F keeps the capture above every window, with zoom up to 400%. Ctrl+Shift+C reads the text in the area and shows it before copying. The history keeps the last 50.",
    },
  },
  {
    illustration: "reopen",
    title: { pt: "Mude os desenhos depois", en: "Change the drawings later" },
    about: {
      pt: "Uma captura salva ou copiada abre de novo com cada desenho separado. A imagem sem eles fica só no seu computador, nunca dentro do arquivo que você envia.",
      en: "A saved or copied capture opens again with each drawing separate. The picture without them stays on your computer, never inside the file you send.",
    },
  },
  {
    illustration: "scroll",
    title: { pt: "Páginas longas numa imagem só", en: "Long pages in one picture" },
    about: {
      pt: "Automático rola até você clicar em Parar. Manual deixa a roda com você, nos dois sentidos. Uma coluna ao lado mostra o que já foi pego.",
      en: "Automatic scrolls until you click Stop. Manual leaves the wheel to you, either way. A column beside it shows what is taken so far.",
    },
  },
  {
    illustration: "record",
    title: { pt: "Grave a área com som", en: "Record the area with sound" },
    about: {
      pt: "Ctrl+Shift+G grava em MP4 a 15, 30 ou 60 quadros por segundo, com o som do computador e, se você ligar, o microfone. O arquivo fica pequeno quando a tela mexe pouco. Depois, faça uma cópia menor para enviar.",
      en: "Ctrl+Shift+G records it as MP4 at 15, 30 or 60 frames a second, with the computer sound and, if you turn it on, the microphone. The file stays small when little moves. Then make a smaller copy to send.",
    },
  },
  {
    illustration: "edit",
    title: { pt: "Corte e desenhe no vídeo", en: "Cut the video and draw on it" },
    about: {
      pt: "O lápis no cartão da gravação abre o editor. Corte o início, o fim ou pedaços do meio, desenhe por cima, escolha quando cada desenho aparece e comprima ali mesmo. A gravação original não muda.",
      en: "The pencil on the recording's card opens the editor. Cut the start, the end or pieces of the middle, draw on top, choose when each drawing shows and compress it right there. The original recording never changes.",
    },
  },
];

const EXTRAS = [
  {
    name: { pt: "QR code", en: "QR code" },
    about: {
      pt: "mostra o link, o Pix ou o texto do código que está na área",
      en: "shows the link, Pix or text of a code in the area",
    },
  },
  {
    name: { pt: "GIF", en: "GIF" },
    about: {
      pt: "de uma gravação de até 1 minuto, sem som",
      en: "of a recording up to 1 minute long, with no sound",
    },
  },
  {
    name: { pt: "Fundo (D)", en: "Background (D)" },
    about: {
      pt: "cor ou degradê, margem, cantos e sombra em volta de um pin",
      en: "a color or gradient, margin, corners and shadow around a pin",
    },
  },
  {
    name: { pt: "Juntar (J)", en: "Join (J)" },
    about: {
      pt: "várias capturas numa imagem só, lado a lado ou em grade",
      en: "several captures in one picture, side by side or in a grid",
    },
  },
  {
    name: { pt: "Tirar uma faixa (K)", en: "Take out a strip (K)" },
    about: {
      pt: "do meio da captura, e o resto se junta",
      en: "from the middle of a capture, and the rest closes up",
    },
  },
  {
    name: { pt: "Lupa (Z)", en: "Magnifier (Z)" },
    about: {
      pt: "mostra um detalhe 2, 3 ou 4 vezes maior ao lado dele",
      en: "shows a detail 2, 3 or 4 times larger beside it",
    },
  },
  {
    name: { pt: "Pixel sob o ponteiro", en: "Pixel under the pointer" },
    about: {
      pt: "aparece ampliado, e C copia a cor em HEX, RGB ou HSL",
      en: "shows enlarged, and C copies its color as HEX, RGB or HSL",
    },
  },
  {
    name: { pt: "Timer", en: "Timer" },
    about: { pt: "de 3 ou 5 segundos, pelo menu da bandeja", en: "of 3 or 5 seconds, from the tray menu" },
  },
  {
    name: { pt: "U", en: "U" },
    about: { pt: "traz de volta qualquer uma das últimas 10 áreas", en: "brings back any of the last 10 areas" },
  },
  {
    name: { pt: "Shift", en: "Shift" },
    about: { pt: "deixa o traço reto, em 0°, 45° ou 90°", en: "keeps a stroke straight, at 0°, 45° or 90°" },
  },
  {
    name: { pt: "Selecionar (V)", en: "Select (V)" },
    about: {
      pt: "move, recolore e apaga vários desenhos juntos",
      en: "moves, recolors and deletes several drawings at once",
    },
  },
  {
    name: { pt: "Desfocar e destacar", en: "Blur and spotlight" },
    about: { pt: "ao lado do pixelar, com raios de 4, 8 e 16 px", en: "beside pixelate, with radii of 4, 8 and 16 px" },
  },
  {
    name: { pt: "Tamanho exato", en: "Exact size" },
    about: {
      pt: "largura e altura digitadas, ou 1:1, 4:3, 16:9, 21:9",
      en: "typed width and height, or 1:1, 4:3, 16:9, 21:9",
    },
  },
  {
    name: { pt: "Cadeado", en: "Lock" },
    about: { pt: "segura a área no lugar para desenhar na borda", en: "holds the area in place to draw on its edge" },
  },
  {
    name: { pt: "Ímã", en: "Magnet" },
    about: {
      pt: "com Ctrl, os lados grudam em bordas a até 6 px",
      en: "with Ctrl, the sides stick to edges within 6 px",
    },
  },
  {
    name: { pt: "Cliques no vídeo", en: "Clicks in the video" },
    about: { pt: "um círculo amarelo em cada um, se você ligar", en: "a yellow circle on each, if you turn it on" },
  },
  {
    name: { pt: "Gravações recentes", en: "Recent recordings" },
    about: { pt: "na bandeja, trazem de volta o cartão das últimas 5", en: "in the tray, bring back the card of the last 5" },
  },
  {
    name: { pt: "Gravação interrompida", en: "Interrupted recording" },
    about: {
      pt: "volta quando o capta abre de novo, menos em H.265",
      en: "comes back when capta opens again, except in H.265",
    },
  },
  {
    name: { pt: "Editar vídeo…", en: "Edit a video…" },
    about: { pt: "na bandeja, abre qualquer MP4 no editor", en: "in the tray, opens any MP4 in the editor" },
  },
  {
    name: { pt: "Fixar o que foi copiado", en: "Pin what you copied" },
    about: {
      pt: "imagem de outro app ou PNG, JPEG, BMP e GIF do disco",
      en: "an image from another app or a PNG, JPEG, BMP or GIF from disk",
    },
  },
  {
    name: { pt: "Copiar com moldura", en: "Copy with a frame" },
    about: {
      pt: "48 px de margem, cantos de 12 px e sombra suave",
      en: "48 px of margin, 12 px corners and a soft shadow",
    },
  },
  {
    name: { pt: "Miniatura", en: "Thumbnail" },
    about: {
      pt: "fica 5 segundos no canto, para arrastar a uma pasta",
      en: "stays 5 seconds in the corner, to drag into a folder",
    },
  },
  {
    name: { pt: "Claro e escuro", en: "Light and dark" },
    about: { pt: "seguindo o Windows, em português e inglês", en: "following Windows, in Portuguese and English" },
  },
  {
    name: { pt: "Atualiza sozinho", en: "Updates itself" },
    about: { pt: "quando está parado, e confere a assinatura antes", en: "while idle, and checks the signature first" },
  },
];

const featureHtml = ({ illustration, title, about }) => `
  <article class="feature">
    <div class="illustration">${ILLUSTRATIONS[illustration]()}</div>
    <div class="about">
      <h3>${bilingual(title)}</h3>
      <p>${bilingual(about)}</p>
    </div>
  </article>`;

const extraHtml = ({ name, about }) => `<li><b>${bilingual(name)}</b> ${bilingual(about)}</li>`;

export function drawFeatures() {
  document.querySelector("#features").innerHTML = FEATURES.map(featureHtml).join("");
  document.querySelector("#extras").innerHTML = EXTRAS.map(extraHtml).join("");
}
