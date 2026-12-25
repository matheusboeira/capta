import { flatColorOf, movedDrawing, restyledDrawing } from "./drawings.js";
import { SCREEN, encloses } from "./geometry.js";
import { privateDetailsIn } from "./reading.js";
import { TOOLS } from "./texts.js";

export const FAMILIES = {
  lines: ["arrow", "line"],
  boxes: ["rectangle", "ellipse"],
  effects: ["pixelate", "spotlight", "blur"],
};

export const session = {
  phase: "idle",
  tool: null,
  faces: { lines: "arrow", boxes: "rectangle", effects: "pixelate" },
  styles: Object.fromEntries(
    Object.keys(TOOLS).map((tool) => [tool, { color: tool === "marker" ? 1 : 0, size: 1, hasBackground: false }]),
  ),
  isSizePanelOpen: false,
  isSizeConfirmed: false,
};

export const familyOf = (tool) => Object.keys(FAMILIES).find((family) => FAMILIES[family].includes(tool));

export const isEffect = (tool) => familyOf(tool) === "effects";

export const hasPicked = () => session.picked.length > 0;

export const isPickedInHand = () => session.tool === "select" && hasPicked();

export const pickedDrawings = () => session.picked.map((index) => session.drawings[index]);

export const hasDrawingTool = () => session.tool !== null && session.tool !== "select";

export function clearDrawings() {
  Object.assign(session, { drawings: [], live: null, past: [], future: [], picked: [] });
}

export function startOver() {
  clearDrawings();
  Object.assign(session, {
    area: null,
    hovered: null,
    box: null,
    gesture: null,
    tool: null,
    isLocked: false,
    ratio: null,
    searched: null,
  });
}

export function remember() {
  session.past.push(session.drawings);
  session.future = [];
}

export function addDrawings(...drawings) {
  remember();
  session.drawings = [...session.drawings, ...drawings];
}

export function stepBack() {
  travel(session.past, session.future);
}

export function stepForward() {
  travel(session.future, session.past);
}

export function takeTool(tool) {
  const family = familyOf(tool);

  if (family) {
    session.faces[family] = tool;
  }

  session.picked = [];
  session.tool = session.tool === tool ? null : tool;
}

function changePicked(change) {
  session.drawings = session.drawings.map((drawing, index) =>
    session.picked.includes(index) ? change(drawing) : drawing,
  );
}

export function movePicked(step) {
  changePicked((drawing) => movedDrawing(drawing, step));
}

export function removePicked() {
  remember();
  session.drawings = session.drawings.filter((_, index) => !session.picked.includes(index));
  session.picked = [];
}

export function duplicatePicked(step) {
  const copies = pickedDrawings().map((drawing) => movedDrawing(drawing, step));
  const first = session.drawings.length;
  addDrawings(...copies);
  session.picked = copies.map((_, index) => first + index);
}

export function currentStyle() {
  return isPickedInHand() ? sharedStyle() : session.styles[session.tool];
}

export function restyle(property, value) {
  if (session.tool === null) {
    return;
  }

  if (!isPickedInHand()) {
    session.styles[session.tool][property] = value;
    return;
  }

  remember();
  changePicked((drawing) => restyledDrawing(drawing, property, value));
}

export function searchDetails() {
  session.searched = session.area;
}

export function visibleDetails() {
  if (!session.searched || !encloses(session.searched, session.area)) {
    return [];
  }

  const names = session.drawings.map((drawing) => drawing.name);

  return privateDetailsIn(session.area).filter((detail) => !names.includes(detail.name));
}

export function hideDetails(details) {
  addDrawings(...details.map(({ name, area }) => ({ kind: "hidden", name, area, fill: flatColorOf(area) })));
}

export function keepRatio() {
  if (!session.ratio) {
    return;
  }

  const { area, ratio } = session;
  const [across, down] = ratio;
  session.area = { ...area, height: Math.min(SCREEN.height - area.y, (area.width * down) / across) };
}

function travel(from, to) {
  if (from.length === 0) {
    return;
  }

  to.push(session.drawings);
  session.drawings = from.pop();
  session.picked = [];
}

function sharedStyle() {
  const [first, ...others] = pickedDrawings();
  const shared = (property) =>
    others.every((drawing) => drawing[property] === first[property]) ? first[property] : null;

  return {
    color: shared("color"),
    size: shared("size"),
    hasBackground: pickedDrawings().some((drawing) => drawing.hasBackground),
  };
}

startOver();
