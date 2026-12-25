import { translate } from "../language.js";
import { fillRounded, isolated, strokeRounded } from "./canvas.js";
import { desktop } from "./desktop.js";
import { boundsOf, paintDrawings } from "./drawings.js";
import { SCREEN, areaAround, clamp } from "./geometry.js";
import { hasDrawingTool, hasPicked, pickedDrawings, session, visibleDetails } from "./session.js";
import { sizeBadgeHtml, sizePanelHtml, tipHtml, toolbarHtml } from "./templates.js";
import { HINTS } from "./texts.js";

export const stage = document.querySelector("#stage");
export const screen = document.querySelector("#screen");
export const toolbar = document.querySelector("#toolbar");
export const sizeBadge = document.querySelector("#size-badge");
export const sizePanel = document.querySelector("#size-panel");

const BLUE = "#3b82f6";
const ORANGE = "#F97316";
const PURPLE = "#9C4DE0";
const FULL_CHROME_WIDTH = 1100;
const SMALLEST_CHROME = 0.62;
const CHROME_GAP = 10;
const PANEL_GAP = 6;
const EDGE_GAP = 4;
const GRIP_REACH = 9;
const GRIPS = [
  { across: 0, down: 0, cursor: "nwse" },
  { across: 0.5, down: 0, cursor: "ns" },
  { across: 1, down: 0, cursor: "nesw" },
  { across: 0, down: 0.5, cursor: "ew" },
  { across: 1, down: 0.5, cursor: "ew" },
  { across: 0, down: 1, cursor: "nesw" },
  { across: 0.5, down: 1, cursor: "ns" },
  { across: 1, down: 1, cursor: "nwse" },
];
const GRIP_DOT = [
  [13, 13, "rgba(0,0,0,.12)"],
  [11.5, 11.5, "rgba(0,0,0,.13)"],
  [10, 10, "#fff"],
  [8, 8, BLUE],
];
const GRIP_LAYERS = {
  ns: [
    [18, 8, BLUE],
    [16, 6, "#fff"],
  ],
  ew: [
    [8, 18, BLUE],
    [6, 16, "#fff"],
  ],
  nwse: GRIP_DOT,
  nesw: GRIP_DOT,
};

const context = screen.getContext("2d");
const hint = document.querySelector("#hint");
const tip = document.querySelector("#tip");

let scale = 1;
let chromeScale = 1;

export const currentScale = () => scale;

export function pointOf(event) {
  const { left, top } = stage.getBoundingClientRect();

  return {
    x: clamp((event.clientX - left) / scale, 0, SCREEN.width),
    y: clamp((event.clientY - top) / scale, 0, SCREEN.height),
  };
}

export function gripAt(point) {
  const reach = GRIP_REACH / scale;

  return grips().find((grip) => Math.abs(point.x - grip.x) <= reach && Math.abs(point.y - grip.y) <= reach);
}

export function fitStage() {
  const { clientWidth: width, clientHeight: height } = stage;
  scale = width / SCREEN.width;
  chromeScale = clamp(width / FULL_CHROME_WIDTH, SMALLEST_CHROME, 1);
  stage.style.setProperty("--chrome-scale", chromeScale);
  screen.width = Math.round(width * pixelDensity());
  screen.height = Math.round(height * pixelDensity());
  render();
}

export function enterPhase(phase) {
  session.phase = phase;

  if (phase !== "editing") {
    session.isSizePanelOpen = false;
    hideTip();
  }

  refreshAll();
}

export function refreshAll() {
  updateTools();
  updateArea();
  render();
}

export function refreshTools() {
  updateTools();
  render();
}

export function refreshArea() {
  updateArea();
  render();
}

export function render() {
  paint();
  placeChrome();
}

export function showTip(button) {
  if (!button?.dataset.tip) {
    return;
  }

  tip.innerHTML = tipHtml(button.dataset);
  tip.classList.add("show");

  const { left, top, width: stageWidth, height: stageHeight } = stage.getBoundingClientRect();
  const owner = button.closest("#toolbar, #size-badge").getBoundingClientRect();
  const target = button.getBoundingClientRect();
  const { width, height } = scaledSizeOf(tip);
  const below = owner.bottom - top + PANEL_GAP;
  const isBelow = below + height <= stageHeight - 2;

  moveTo(tip, {
    x: clamp(target.left - left + target.width / 2 - width / 2, 2, stageWidth - width - 2),
    y: isBelow ? below : owner.top - top - PANEL_GAP - height,
  });
}

export function hideTip() {
  tip.classList.remove("show");
}

function updateTools() {
  const { phase } = session;
  const isEditing = phase === "editing";
  const isHinting = phase === "picking" || (isEditing && session.tool === null);
  stage.classList.remove("idle", "picking", "editing");
  stage.classList.add(phase);
  stage.classList.toggle("drawing", isEditing && hasDrawingTool());
  hint.textContent = isHinting ? translate(HINTS[phase]) : "";

  if (isEditing) {
    toolbar.innerHTML = toolbarHtml();
    hideTip();
  }
}

function updateArea() {
  const { area, isSizePanelOpen, isSizeConfirmed } = session;
  sizeBadge.classList.toggle("confirmed", isSizeConfirmed);
  sizeBadge.innerHTML = area ? sizeBadgeHtml() : "";
  sizePanel.innerHTML = area && isSizePanelOpen ? sizePanelHtml() : "";
}

function pixelDensity() {
  return window.devicePixelRatio || 1;
}

function grips() {
  const { area, isLocked } = session;

  if (!area || isLocked) {
    return [];
  }

  return GRIPS.map((grip) => ({
    ...grip,
    x: area.x + area.width * grip.across,
    y: area.y + area.height * grip.down,
  }));
}

function paint() {
  const { phase, area, hovered } = session;
  const density = scale * pixelDensity();
  context.setTransform(density, 0, 0, density, 0, 0);
  context.drawImage(desktop.canvas, 0, 0, SCREEN.width, SCREEN.height);

  if (phase === "idle") {
    return;
  }

  paintShade(area);

  if (phase === "picking" && hovered) {
    paintHovered(hovered);
  }

  if (phase === "editing") {
    paintInsideArea(area);
  }

  if (area) {
    context.lineWidth = 1.2 / scale;
    context.strokeStyle = BLUE;
    context.strokeRect(area.x, area.y, area.width, area.height);
  }

  if (phase === "editing") {
    grips().forEach(paintGrip);
  }
}

function paintShade(area) {
  isolated(context, () => {
    context.beginPath();
    context.rect(SCREEN.x, SCREEN.y, SCREEN.width, SCREEN.height);

    if (area) {
      context.rect(area.x, area.y, area.width, area.height);
    }

    context.fillStyle = "rgba(0,0,0,.42)";
    context.fill("evenodd");
  });
}

function paintHovered({ x, y, width, height }) {
  isolated(context, () => {
    context.fillStyle = "rgba(59,130,246,.04)";
    context.fillRect(x, y, width, height);
    context.setLineDash([4, 3]);
    context.lineWidth = 1.4;
    context.strokeStyle = BLUE;
    context.strokeRect(x + 0.7, y + 0.7, width - 1.4, height - 1.4);
  });
}

function paintInsideArea(area) {
  const { drawings, live, tool } = session;

  isolated(context, () => {
    context.beginPath();
    context.rect(area.x, area.y, area.width, area.height);
    context.clip();
    paintDrawings(context, live ? [...drawings, live] : drawings, area);

    if (tool === "pixelate") {
      visibleDetails().forEach(paintDetail);
    }

    if (hasPicked()) {
      paintPicked(pickedDrawings().map(boundsOf));
    }

    if (session.box) {
      paintBox(session.box);
    }
  });
}

function paintDetail({ area }) {
  isolated(context, () => {
    context.setLineDash([3, 3]);
    fillRounded(context, area, 4, "rgba(156,77,224,.08)");
    strokeRounded(context, area, 4, PURPLE, 1.1);
  });
}

function paintPicked(outlines) {
  const radius = 3 / scale;

  if (outlines.length > 1) {
    outlines.forEach((outline) => strokeRounded(context, outline, radius, "rgba(249,115,22,.6)", 1 / scale));
  }

  strokeRounded(context, areaAround(outlines), radius, ORANGE, 1.5 / scale);
}

function paintBox({ x, y, width, height }) {
  isolated(context, () => {
    context.fillStyle = "rgba(249,115,22,.05)";
    context.fillRect(x, y, width, height);
    context.setLineDash([1.5 / scale, 3 / scale]);
    context.lineCap = "round";
    context.lineWidth = 1.5 / scale;
    context.strokeStyle = ORANGE;
    context.strokeRect(x, y, width, height);
  });
}

function paintGrip({ x, y, cursor }) {
  GRIP_LAYERS[cursor].forEach(([across, down, color]) => {
    const [width, height] = [across / scale, down / scale];
    fillRounded(context, { x: x - width / 2, y: y - height / 2, width, height }, Math.min(width, height) / 2, color);
  });
}

function placeChrome() {
  const { phase, area, isSizePanelOpen } = session;
  const hasArea = phase !== "idle" && Boolean(area);
  toolbar.style.display = hasArea && phase === "editing" ? "block" : "none";
  sizeBadge.style.display = hasArea ? "flex" : "none";
  sizePanel.classList.toggle("show", hasArea && isSizePanelOpen);

  if (!hasArea) {
    return;
  }

  placeSizeBadge(area);
  placeToolbar(area);
}

function placeSizeBadge(area) {
  const { clientWidth, clientHeight } = stage;
  const badge = scaledSizeOf(sizeBadge);
  const panel = scaledSizeOf(sizePanel);
  const above = area.y * scale - CHROME_GAP - badge.height;
  const top = above < 0 ? area.y * scale + CHROME_GAP : above;
  const left = clamp(area.x * scale, 0, clientWidth - badge.width);
  const below = top + badge.height + PANEL_GAP;
  const panelTop = below + panel.height > clientHeight ? Math.max(0, top - PANEL_GAP - panel.height) : below;

  moveTo(sizeBadge, { x: left, y: top });
  moveTo(sizePanel, { x: clamp(left, 0, clientWidth - panel.width), y: panelTop });
}

function placeToolbar(area) {
  const { clientWidth, clientHeight } = stage;
  const { width, height } = scaledSizeOf(toolbar);
  const bottom = (area.y + area.height) * scale;
  const places = [bottom + CHROME_GAP, area.y * scale - CHROME_GAP - height, bottom - CHROME_GAP - height];
  const fits = (top) => top >= EDGE_GAP && top + height <= clientHeight - EDGE_GAP;

  moveTo(toolbar, {
    x: clamp((area.x + area.width) * scale - width, EDGE_GAP, clientWidth - width - EDGE_GAP),
    y: Math.max(EDGE_GAP, places.find(fits) ?? places.at(-1)),
  });
}

function scaledSizeOf(element) {
  return { width: element.offsetWidth * chromeScale, height: element.offsetHeight * chromeScale };
}

function moveTo(element, { x, y }) {
  element.style.left = `${x}px`;
  element.style.top = `${y}px`;
}
