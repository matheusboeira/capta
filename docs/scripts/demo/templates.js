import { icon } from "../icons.js";
import { translate } from "../language.js";
import { COLORS } from "./drawings.js";
import { PICTURE_SCALE } from "./desktop.js";
import { FAMILIES, currentStyle, familyOf, isEffect, isPickedInHand, session, visibleDetails } from "./session.js";
import { ACTIONS, COLOR_NAMES, NOTICES, SIZE_NAMES, SIZE_PANEL, TOOLS } from "./texts.js";

export const RATIOS = [null, [1, 1], [4, 3], [16, 9], [21, 9]];

const PRESETS = [
  [1280, 720],
  [1920, 1080],
  [1080, 1080],
  [800, 600],
];
const DOT_WIDTHS = [4, 7, 10];
const DIVIDER = '<span class="divider"></span>';
const WIDE_DIVIDER = '<span class="divider wide"></span>';
const SPACER = '<span class="spacer"></span>';

const pixelsOf = ({ width, height }) => [width, height].map((side) => Math.round(side * PICTURE_SCALE));

export function toolbarHtml() {
  const { faces, drawings, past, future } = session;
  const hasDrawings = drawings.length > 0;
  const tools = ["pen", faces.lines, faces.boxes, "marker", "text", "badge", faces.effects];

  const history = [
    button("undo", icon("undo"), ACTIONS.undo, past.length > 0 ? "" : "off"),
    button("redo", icon("redo"), ACTIONS.redo, future.length > 0 ? "" : "off"),
  ];
  const motion = [
    button(
      "record",
      icon("record"),
      hasDrawings ? ACTIONS.recordUnavailable : ACTIONS.record,
      hasDrawings ? "off" : "",
    ),
    button(
      "scroll",
      icon("scroll"),
      hasDrawings ? ACTIONS.scrollUnavailable : ACTIONS.scroll,
      hasDrawings ? "off" : "",
    ),
  ];
  const endings = [
    button("copyText", icon("copyText"), ACTIONS.copyText),
    button("pin", icon("pin"), ACTIONS.pin),
    button("save", icon("save"), ACTIONS.save),
    button("copy", icon("copy"), ACTIONS.copy, "primary"),
    button("close", icon("close"), ACTIONS.close),
  ];
  const start = [[toolButton("select")], tools.map(toolButton), history].map(group).join(DIVIDER);
  const end = [motion, endings].map(group).join(DIVIDER);

  return `<div class="row main-row">${start}${SPACER}${DIVIDER}${end}</div>${optionsRow()}`;
}

export function sizeBadgeHtml() {
  const { area, ratio, isLocked, isSizePanelOpen, isSizeConfirmed } = session;
  const lock = isLocked ? ACTIONS.unlock : ACTIONS.lock;
  const parts = [
    `${isSizeConfirmed ? icon("check", "check") : ""}<span class="size">${pixelsOf(area).join(" × ")}</span>`,
    ratio && `<span class="ratio">${ratio.join(":")}</span>`,
    button("lock", icon(isLocked ? "lock" : "unlock"), lock, isLocked ? "on" : ""),
    button("exactSize", icon("chevron"), ACTIONS.exactSize, isSizePanelOpen ? "on" : ""),
  ];

  return parts.filter(Boolean).join(DIVIDER);
}

export function sizePanelHtml() {
  const [width, height] = pixelsOf(session.area);
  const ratios = RATIOS.map((ratio, index) => {
    const name = ratio ? ratio.join(":") : translate(SIZE_PANEL.free);

    return `<button type="button" data-action="ratio:${index}" class="${session.ratio === ratio ? "on" : ""}">${name}</button>`;
  });
  const presets = PRESETS.map(
    (size) =>
      `<button type="button" class="preset" data-action="preset:${size.join("x")}">${size.join(" × ")}</button>`,
  );

  return `
    <div class="fields">
      ${sizeField("width", width)}
      <span class="times">×</span>
      ${sizeField("height", height)}
      <button type="button" class="apply" data-action="apply">${translate(SIZE_PANEL.apply)}</button>
    </div>
    <p class="caption">${translate(SIZE_PANEL.ratio)}</p>
    <div class="ratios">${ratios.join("")}</div>
    <p class="caption">${translate(SIZE_PANEL.presets)}</p>
    ${presets.join("")}`;
}

export function copiedCardHtml({ picture, width, height }) {
  const ring = `
    <svg class="ring" viewBox="0 0 28 28" aria-hidden="true">
      <circle class="track" cx="14" cy="14" r="12"/>
      <circle class="arc" cx="14" cy="14" r="12"/>
    </svg>`;

  return `
    <div class="well"><img alt="" src="${picture}"></div>
    <div class="foot">
      <div class="title">${translate(NOTICES.copied)}<small>${width} × ${height}</small></div>
      ${button("draw", icon("pen"), ACTIONS.draw)}
      ${button("pin", icon("pin"), ACTIONS.pin)}
      ${button("save", icon("save"), ACTIONS.save)}
      ${button("close", ring + icon("close"), ACTIONS.close)}
    </div>`;
}

export function pinHtml(picture) {
  const close = translate(ACTIONS.close);

  return `
    <img alt="" src="${picture}">
    <div class="controls"><button type="button" aria-label="${close}">${icon("close")}</button></div>`;
}

export function tipHtml({ tip, key }) {
  return `<span>${tip}</span>${key ? `<kbd>${key}</kbd>` : ""}`;
}

function button(action, content, name, state = "") {
  const tip = translate(name);
  const label = [tip, name.key].filter(Boolean).join(" ");

  return `<button type="button" class="${state}" data-action="${action}" data-tip="${tip}" data-key="${name.key}" aria-label="${label}">${content}</button>`;
}

function group(buttons) {
  return `<span class="group">${buttons.join("")}</span>`;
}

function toolButton(tool) {
  const color = COLORS[session.styles[tool].color];
  const hasColor = tool !== "select" && !isEffect(tool);
  const trace = hasColor ? `<i class="trace" style="background:${color}"></i>` : "";

  return button(`tool:${tool}`, icon(tool) + trace, TOOLS[tool], session.tool === tool ? "on" : "");
}

function optionsRow() {
  if (session.tool === null) {
    return "";
  }

  const slots = optionSlots().map((slot) => `<span class="slot">${slot}</span>`);

  return `<div class="row options">${slots.join(WIDE_DIVIDER)}${SPACER}${optionsEnd()}</div>`;
}

function optionSlots() {
  const { tool } = session;

  if (isPickedInHand()) {
    return [colorButtons(), sizeButtons("#fff"), button("delete", icon("trash"), ACTIONS.delete, "option delete")];
  }

  if (tool === "select") {
    return [];
  }

  if (tool === "spotlight") {
    return [familyButtons()];
  }

  if (isEffect(tool)) {
    return [familyButtons(), sizeButtons("#fff")];
  }

  return [colorButtons(), sizeButtons(COLORS[currentStyle().color]), familyButtons() + backgroundButton()].filter(
    Boolean,
  );
}

function optionsEnd() {
  const { name, key } = { name: translate(TOOLS[session.tool]), key: TOOLS[session.tool].key };

  if (session.tool === "pixelate") {
    const action = visibleDetails().length > 0 ? "hideDetails" : "findDetails";
    const text = `<span class="word">${translate(ACTIONS[action])}</span>`;

    return button(action, text, ACTIONS[action], "hide-all");
  }

  return `<span class="title">${name}${isPickedInHand() ? "" : `<kbd>${key}</kbd>`}</span>`;
}

function colorButtons() {
  const { color } = currentStyle();

  return COLORS.map((paint, index) => {
    const swatch = `<span class="swatch" style="background:${paint}"></span>`;

    return button(`color:${index}`, swatch, COLOR_NAMES[index], `option ring ${color === index ? "on" : ""}`);
  }).join("");
}

function sizeButtons(paint) {
  const { size } = currentStyle();

  return DOT_WIDTHS.map((width, index) => {
    const dot = `<span class="dot" style="width:${width}px;height:${width}px;background:${paint}"></span>`;

    return button(`size:${index}`, dot, SIZE_NAMES[index], `option ring ${size === index ? "on" : ""}`);
  }).join("");
}

function familyButtons() {
  const members = FAMILIES[familyOf(session.tool)] ?? [];

  return members
    .map((tool) => {
      const isWord = isEffect(tool);
      const content = isWord ? `<span class="word">${translate(TOOLS[tool])}</span>` : icon(tool);
      const state = session.tool === tool ? "on" : "";

      return button(`variant:${tool}`, content, TOOLS[tool], `option ${isWord ? "word" : ""} ${state}`);
    })
    .join("");
}

function backgroundButton() {
  if (session.tool !== "text") {
    return "";
  }

  return button(
    "background",
    icon("background"),
    ACTIONS.background,
    `option ${currentStyle().hasBackground ? "on" : ""}`,
  );
}

function sizeField(side, value) {
  const name = translate(SIZE_PANEL[side]);

  return `<label><span>${name}</span><input name="${side}" inputmode="numeric" value="${value}"></label>`;
}
