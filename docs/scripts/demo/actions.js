import { PICTURE_SCALE } from "./desktop.js";
import { SCREEN, clamp } from "./geometry.js";
import { copyPicture, copyWords, download, hideCard, pictureOf, pinPicture, showCard, showNotice } from "./output.js";
import { textIn } from "./reading.js";
import {
  clearDrawings,
  hasPicked,
  hideDetails,
  isPickedInHand,
  keepRatio,
  movePicked,
  remember,
  removePicked,
  restyle,
  searchDetails,
  session,
  startOver,
  stepBack,
  stepForward,
  takeTool,
  visibleDetails,
} from "./session.js";
import { RATIOS } from "./templates.js";
import { dropTyping, finishTyping, placeTyping } from "./typing.js";
import { enterPhase, refreshAll, refreshArea, refreshTools, stage } from "./view.js";

const FLASH_TIME = 300;
const CONFIRMATION_TIME = 1100;
const SMALLEST_SIDE = 12;
const PIXEL = 1 / PICTURE_SCALE;
const LONG_STEP = 10;
const FOUND_NOTICES = ["foundNone", "foundOne"];

let copied = null;
let confirmationEnd;

export function startCapture() {
  if (session.phase !== "idle") {
    return;
  }

  hideCard();
  startOver();
  enterPhase("picking");
  stage.classList.add("flash");
  setTimeout(() => stage.classList.remove("flash"), FLASH_TIME);
  stage.focus({ preventScroll: true });
}

export function pickAgain() {
  clearDrawings();
  session.area = null;
  enterPhase("picking");
}

export function cancelCapture() {
  dropTyping();
  leaveCapture();
}

export function stepOut() {
  if (hasPicked()) {
    session.picked = [];
    refreshTools();
    return;
  }

  if (session.tool !== null) {
    chooseTool(session.tool);
    return;
  }

  cancelCapture();
}

export function copy() {
  const { canvas, picture } = finishedPicture();
  const { area, drawings } = session;
  copyPicture(canvas);
  copied = { area, drawings, picture, width: canvas.width, height: canvas.height };
  leaveCapture();
  showCard(copied);
}

export function pin() {
  const { area } = session;
  const { picture } = finishedPicture();
  leaveCapture();
  pinPicture(picture, area);
}

export function save() {
  download(finishedPicture().picture);
  refreshTools();
}

export function copyText() {
  const words = textIn(session.area);

  if (!words) {
    showNotice("noText");
    return;
  }

  copyWords(words);
  showNotice("textCopied");
}

export function pinCopied() {
  hideCard();
  pinPicture(copied.picture, copied.area);
}

export function saveCopied() {
  download(copied.picture);
}

export function drawOnCopied() {
  hideCard();
  startOver();
  session.area = copied.area;
  session.drawings = copied.drawings;
  enterPhase("editing");
}

export function announceAppOnly() {
  showNotice("appOnly");
}

export function undo() {
  finishTyping();
  stepBack();
  refreshTools();
}

export function redo() {
  stepForward();
  refreshTools();
}

export function chooseTool(tool) {
  finishTyping();
  takeTool(tool);
  refreshTools();
}

export function chooseVariant(tool) {
  if (session.tool !== tool) {
    chooseTool(tool);
  }
}

export function chooseStyle(property, value) {
  restyle(property, value);
  placeTyping();
  refreshTools();
}

export function findDetails() {
  searchDetails();
  refreshTools();

  const { length } = visibleDetails();
  showNotice(FOUND_NOTICES[length] ?? "found", length);
}

export function hideAllDetails() {
  const details = visibleDetails();

  if (details.length > 0) {
    hideDetails(details);
    refreshTools();
  }
}

export function deletePicked() {
  removePicked();
  refreshTools();
}

export function toggleLock() {
  session.isLocked = !session.isLocked;
  session.isSizePanelOpen = session.isSizePanelOpen && !session.isLocked;
  refreshArea();
}

export function toggleSizePanel() {
  session.isSizePanelOpen = !session.isSizePanelOpen && !session.isLocked;
  refreshArea();
}

export function closeSizePanel() {
  session.isSizePanelOpen = false;
  refreshArea();
}

export function chooseRatio(index) {
  session.ratio = RATIOS[index];
  keepRatio();
  refreshArea();
}

export function applySize(pixelWidth, pixelHeight) {
  const { area } = session;
  const width = clamp(pixelWidth, SMALLEST_SIDE, SCREEN.width * PICTURE_SCALE) / PICTURE_SCALE;
  const height = clamp(pixelHeight, SMALLEST_SIDE, SCREEN.height * PICTURE_SCALE) / PICTURE_SCALE;
  const x = Math.min(area.x, SCREEN.width - width);
  const y = Math.min(area.y, SCREEN.height - height);

  session.area = { x, y, width, height };
  confirmSize();
}

export function applyPreset(width, height) {
  session.ratio = null;
  applySize(width, height);
}

export function nudge(direction, isShifted) {
  if (isPickedInHand()) {
    const length = isShifted ? LONG_STEP * PIXEL : PIXEL;
    remember();
    movePicked({ x: direction.x * length, y: direction.y * length });
    refreshAll();
    return;
  }

  if (session.isLocked) {
    return;
  }

  session.area = isShifted ? resizedBy(session.area, direction) : movedBy(session.area, direction);
  refreshArea();
}

function finishedPicture() {
  finishTyping();
  session.picked = [];
  session.live = null;
  const canvas = pictureOf(session.area, session.drawings);

  return { canvas, picture: canvas.toDataURL("image/png") };
}

function leaveCapture() {
  Object.assign(session, { area: null, hovered: null, box: null, gesture: null, live: null, picked: [] });
  enterPhase("idle");
}

function confirmSize() {
  session.isSizeConfirmed = true;
  clearTimeout(confirmationEnd);

  confirmationEnd = setTimeout(() => {
    session.isSizeConfirmed = false;
    refreshArea();
  }, CONFIRMATION_TIME);

  refreshArea();
}

function resizedBy(area, direction) {
  return {
    ...area,
    width: clamp(area.width + direction.x * PIXEL, SMALLEST_SIDE * PIXEL, SCREEN.width - area.x),
    height: clamp(area.height + direction.y * PIXEL, SMALLEST_SIDE * PIXEL, SCREEN.height - area.y),
  };
}

function movedBy(area, direction) {
  return {
    ...area,
    x: clamp(area.x + direction.x * PIXEL, 0, SCREEN.width - area.width),
    y: clamp(area.y + direction.y * PIXEL, 0, SCREEN.height - area.height),
  };
}
