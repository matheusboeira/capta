import { translate } from "../language.js";
import {
  FULL_TURN,
  fillRounded,
  isolated,
  newCanvas,
  roundedPath,
  strokeLines,
  strokeRounded,
  textWidth,
  fontOf,
} from "./canvas.js";
import { SCREEN, contains } from "./geometry.js";

export const PICTURE_SCALE = 2;

const TASKBAR = { x: 0, y: SCREEN.height - 36, width: SCREEN.width, height: 36 };
const BOARD_WINDOW = { x: 60, y: 40, width: 610, height: 410 };
const NOTES_WINDOW = { x: 702, y: 96, width: 212, height: 226 };
const TITLE_BAR_HEIGHT = 34;
const WINDOW_RADIUS = 10;
const MENU_WIDTH = 146;

const TEXTS = {
  boardTitle: { pt: "Lançamento 2.0 · Quadro", en: "Launch 2.0 · Board" },
  boardName: { pt: "Lançamento 2.0", en: "Launch 2.0" },
  newCard: { pt: "+ Novo cartão", en: "+ New card" },
  notesTitle: { pt: "Notas", en: "Notes" },
};

const MENU = [
  { pt: "Início", en: "Home" },
  { pt: "Quadros", en: "Boards" },
  { pt: "Calendário", en: "Calendar" },
  { pt: "Equipe", en: "Team" },
  { pt: "Ajustes", en: "Settings" },
];

const NOTES = [
  { pt: "Reunião às 14h", en: "Meeting at 2 pm" },
  { pt: "Mandar o print do bug", en: "Send the bug screenshot" },
  { pt: "para o Rafa até 16h", en: "to Rafa by 4 pm" },
  { pt: "Build 0.14.0 ok", en: "Build 0.14.0 ok" },
  { pt: "Rafa: (11) 5555-0142", en: "Rafa: (11) 5555-0142" },
];

const TAG_COLORS = { design: "#fde68a", ui: "#bfdbfe", docs: "#ddd6fe", core: "#fecaca" };

const COLUMNS = [
  {
    name: { pt: "A fazer", en: "To do" },
    cards: [
      { title: { pt: "Tela de login", en: "Login screen" }, detail: { pt: "2 tarefas", en: "2 tasks" }, tag: "design" },
      { title: { pt: "Ícones novos", en: "New icons" }, detail: { pt: "para sexta", en: "due Friday" }, tag: "ui" },
      { title: { pt: "Revisar textos", en: "Proofread copy" }, detail: { pt: "Rafa", en: "Rafa" }, tag: "docs" },
    ],
  },
  {
    name: { pt: "Fazendo", en: "Doing" },
    cards: [
      { title: { pt: "Exportar PDF", en: "Export to PDF" }, detail: { pt: "3 de 5", en: "3 of 5" }, tag: "core" },
      { title: { pt: "Atalhos", en: "Shortcuts" }, detail: { pt: "Ana", en: "Ana" }, tag: "ui" },
    ],
  },
  {
    name: { pt: "Feito", en: "Done" },
    cards: [
      { title: { pt: "Tema escuro", en: "Dark theme" }, detail: { pt: "entregue", en: "shipped" }, tag: "ui" },
      {
        title: { pt: "Contato", en: "Contact" },
        detail: { pt: "ana@exemplo.com", en: "ana@example.com" },
        tag: "docs",
      },
    ],
  },
];

const TASKBAR_APPS = ["#3b82f6", "#f59e0b", "#22c55e", "#e5e7eb", "#a855f7"];

class Desktop {
  constructor() {
    this.canvas = newCanvas(SCREEN.width * PICTURE_SCALE, SCREEN.height * PICTURE_SCALE);
    this.context = this.canvas.getContext("2d");
    this.elements = [];
    this.texts = [];
  }

  paint() {
    this.context.setTransform(PICTURE_SCALE, 0, 0, PICTURE_SCALE, 0, 0);
    this.elements = [];
    this.texts = [];

    this.paintWallpaper();
    this.paintBoard();
    this.paintNotes();
    this.paintTaskbar();
  }

  elementAt(point) {
    const under = this.elements.filter((element) => contains(element, point));

    return under.reduce((best, element) => (sizeOf(element) < sizeOf(best) ? element : best), under[0]);
  }

  write(text, { x, y, size, color, weight = 500 }) {
    this.context.font = fontOf(size, weight);
    this.context.fillStyle = color;
    this.context.fillText(text, x, y);
  }

  writeReadable(text, look) {
    this.write(text, look);

    this.texts.push({
      text,
      size: look.size,
      weight: look.weight,
      x: look.x,
      y: look.y - look.size,
      width: textWidth(text, look.size, look.weight),
      height: look.size * 1.3,
    });
  }

  paintWallpaper() {
    const { context } = this;
    const sky = context.createLinearGradient(0, 0, SCREEN.width, SCREEN.height);
    sky.addColorStop(0, "#1f4778");
    sky.addColorStop(1, "#0b1a2f");
    context.fillStyle = sky;
    context.fillRect(0, 0, SCREEN.width, SCREEN.height);

    context.fillStyle = "rgba(120,180,255,.10)";
    context.beginPath();
    context.arc(860, 70, 230, 0, FULL_TURN);
    context.fill();

    context.fillStyle = "rgba(20,40,70,.55)";
    context.beginPath();
    context.ellipse(160, 560, 420, 170, 0, 0, FULL_TURN);
    context.fill();
  }

  paintWindow(area, title, background, titleBackground) {
    const { context } = this;

    isolated(context, () => {
      context.shadowColor = "rgba(0,0,0,.45)";
      context.shadowBlur = 34;
      context.shadowOffsetY = 12;
      fillRounded(context, area, WINDOW_RADIUS, background);
    });

    this.fillInside(area, { ...area, height: TITLE_BAR_HEIGHT }, titleBackground);
    this.writeReadable(title, { x: area.x + 14, y: area.y + 22, size: 13, color: "#30343b", weight: 600 });
    this.paintWindowButtons(area.x + area.width - 16, area.y);
    this.elements.push(area, { ...area, height: TITLE_BAR_HEIGHT });
  }

  fillInside(window, area, color) {
    const { context } = this;

    isolated(context, () => {
      roundedPath(context, window, WINDOW_RADIUS);
      context.clip();
      context.fillStyle = color;
      context.fillRect(area.x, area.y, area.width, area.height);
    });
  }

  paintWindowButtons(right, top) {
    const close = [
      [
        [right - 4, top + 13],
        [right + 4, top + 21],
      ],
      [
        [right + 4, top + 13],
        [right - 4, top + 21],
      ],
    ];
    const minimize = [
      [right - 36, top + 17],
      [right - 28, top + 17],
    ];

    strokeLines(this.context, [...close, minimize], "#6b7280", 1.3);
    this.context.strokeRect(right - 20, top + 13, 8, 8);
  }

  paintBoard() {
    const { x, y, width, height } = BOARD_WINDOW;
    const menu = { x, y: y + TITLE_BAR_HEIGHT, width: MENU_WIDTH, height: height - TITLE_BAR_HEIGHT };

    this.paintWindow(BOARD_WINDOW, translate(TEXTS.boardTitle), "#ffffff", "#f1f3f6");
    this.fillInside(BOARD_WINDOW, menu, "#f7f8fa");
    this.elements.push(menu);
    MENU.forEach((item, index) => this.paintMenuItem(translate(item), index));

    this.writeReadable(translate(TEXTS.boardName), { x: x + 164, y: y + 74, size: 18, color: "#14171c", weight: 800 });
    this.elements.push({ x: x + 160, y: y + 52, width: 170, height: 30 });
    this.paintNewCardButton({ x: x + width - 128, y: y + 50, width: 112, height: 30 });
    COLUMNS.forEach((column, index) =>
      this.paintColumn(column, { x: x + 160 + index * 148, y: y + 96, width: 138, height: 300 }),
    );
  }

  paintMenuItem(name, index) {
    const isCurrent = index === 0;
    const area = { x: BOARD_WINDOW.x + 10, y: BOARD_WINDOW.y + 48 + index * 34, width: 126, height: 28 };

    if (isCurrent) {
      fillRounded(this.context, area, 7, "#e3ecfd");
    }

    fillRounded(
      this.context,
      { x: area.x + 10, y: area.y + 8, width: 12, height: 12 },
      3,
      isCurrent ? "#3b82f6" : "#c3c8d1",
    );
    this.writeReadable(name, {
      x: area.x + 32,
      y: area.y + 19,
      size: 12.5,
      color: isCurrent ? "#1d4ed8" : "#4b5160",
      weight: isCurrent ? 600 : 500,
    });
    this.elements.push(area);
  }

  paintNewCardButton(area) {
    const text = translate(TEXTS.newCard);
    const left = area.x + area.width / 2 - textWidth(text, 12.5, 600) / 2;

    fillRounded(this.context, area, 7, "#3b82f6");
    this.writeReadable(text, { x: left, y: area.y + 19, size: 12.5, color: "#fff", weight: 600 });
    this.elements.push(area);
  }

  paintColumn({ name, cards }, area) {
    const title = translate(name);
    const top = area.y + 20;

    fillRounded(this.context, area, 8, "#f1f3f6");
    this.elements.push(area);
    this.writeReadable(title, { x: area.x + 10, y: top, size: 12, color: "#4b5160", weight: 700 });
    this.write(String(cards.length), {
      x: area.x + 16 + textWidth(title, 12, 700),
      y: top,
      size: 12,
      color: "#9aa1ad",
      weight: 600,
    });
    cards.forEach((card, index) =>
      this.paintCard(card, { x: area.x + 8, y: area.y + 32 + index * 86, width: 122, height: 76 }),
    );
  }

  paintCard({ title, detail, tag }, area) {
    const { context } = this;
    const left = area.x + 10;

    isolated(context, () => {
      context.shadowColor = "rgba(15,23,42,.08)";
      context.shadowBlur = 4;
      context.shadowOffsetY = 1;
      fillRounded(context, area, 7, "#fff");
    });

    strokeRounded(context, area, 7, "#e3e6eb", 1);
    this.elements.push(area);
    this.writeReadable(translate(title), { x: left, y: area.y + 22, size: 12.5, color: "#1f2328", weight: 600 });
    this.writeReadable(translate(detail), { x: left, y: area.y + 40, size: 11, color: "#6b7280" });
    fillRounded(
      context,
      { x: left, y: area.y + 50, width: textWidth(tag, 10, 700) + 14, height: 16 },
      8,
      TAG_COLORS[tag],
    );
    this.write(tag, { x: left + 7, y: area.y + 62, size: 10, color: "#374151", weight: 700 });
  }

  paintNotes() {
    const { x, y } = NOTES_WINDOW;

    this.paintWindow(NOTES_WINDOW, translate(TEXTS.notesTitle), "#fff8d9", "#fbeeb3");

    NOTES.map(translate).forEach((note, index) => {
      const line = y + 62 + index * 28;
      this.writeReadable(note, { x: x + 16, y: line, size: 13, color: "#3d3a2e" });
      this.elements.push({ x: x + 12, y: line - 17, width: textWidth(note, 13) + 8, height: 22 });
    });

    strokeLines(
      this.context,
      [
        [
          [x + 128, y + 140],
          [x + 133, y + 145],
          [x + 142, y + 134],
        ],
      ],
      "#43a047",
      2.2,
    );
  }

  paintTaskbar() {
    const { context } = this;
    context.fillStyle = "rgba(16,18,24,.94)";
    context.fillRect(TASKBAR.x, TASKBAR.y, TASKBAR.width, TASKBAR.height);
    this.elements.push(TASKBAR);

    TASKBAR_APPS.forEach((color, index) => {
      const area = { x: SCREEN.width / 2 - 70 + index * 30, y: TASKBAR.y + 8, width: 20, height: 20 };

      isolated(context, () => {
        context.globalAlpha = 0.85;
        fillRounded(context, area, 5, color);
      });

      this.elements.push({ x: area.x - 3, y: area.y - 3, width: 26, height: 26 });
    });

    this.paintTrayIcon(SCREEN.width - 96, TASKBAR.y + 9);
    this.writeReadable("09:41", { x: SCREEN.width - 62, y: TASKBAR.y + 23, size: 12, color: "#e5e7eb", weight: 600 });
  }

  paintTrayIcon(left, top) {
    const [near, far] = [4, 14];
    const corner = (x, y, towardsX, towardsY) => [
      [left + x, top + y + towardsY],
      [left + x, top + y],
      [left + x + towardsX, top + y],
    ];

    fillRounded(this.context, { x: left, y: top, width: 18, height: 18 }, 5, "#3b82f6");
    strokeLines(
      this.context,
      [corner(near, near, 3, 3), corner(far, near, -3, 3), corner(far, far, -3, -3), corner(near, far, 3, -3)],
      "#fff",
      1.6,
    );
    this.elements.push({ x: left - 3, y: top - 3, width: 24, height: 24 });
  }
}

const sizeOf = ({ width, height }) => width * height;

export const desktop = new Desktop();
