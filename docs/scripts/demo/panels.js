import {
  announceAppOnly,
  applyPreset,
  applySize,
  cancelCapture,
  chooseRatio,
  chooseStyle,
  chooseTool,
  chooseVariant,
  closeSizePanel,
  copy,
  copyText,
  deletePicked,
  drawOnCopied,
  findDetails,
  hideAllDetails,
  pin,
  pinCopied,
  redo,
  save,
  saveCopied,
  startCapture,
  toggleLock,
  toggleSizePanel,
  undo,
} from "./actions.js";
import { hideCard } from "./output.js";
import { currentStyle, session } from "./session.js";
import { hideTip, showTip, sizeBadge, sizePanel, stage, toolbar } from "./view.js";

const TOOLBAR_ACTIONS = {
  tool: chooseTool,
  variant: chooseVariant,
  color: (index) => chooseStyle("color", Number(index)),
  size: (index) => chooseStyle("size", Number(index)),
  background: () => chooseStyle("hasBackground", !currentStyle().hasBackground),
  delete: deletePicked,
  findDetails,
  hideDetails: hideAllDetails,
  undo,
  redo,
  record: announceAppOnly,
  scroll: announceAppOnly,
  copyText,
  pin,
  save,
  copy,
  close: cancelCapture,
};

const BADGE_ACTIONS = { lock: toggleLock, exactSize: toggleSizePanel };

const SIZE_ACTIONS = {
  apply: applyTypedSize,
  ratio: (index) => chooseRatio(Number(index)),
  preset: (size) => applyPreset(...size.split("x").map(Number)),
};

const CARD_ACTIONS = { draw: drawOnCopied, pin: pinCopied, save: saveCopied, close: hideCard };

const SIZE_KEYS = { Enter: applyTypedSize, Escape: closeSizePanel };

const sizeFields = () => ({
  width: sizePanel.querySelector("[name=width]"),
  height: sizePanel.querySelector("[name=height]"),
});

function runActionsOf(panel, actions) {
  panel.addEventListener("click", (event) => {
    const button = event.target.closest("button:not(.off)");

    if (!button) {
      return;
    }

    const [name, value] = button.dataset.action.split(":");
    actions[name](value);
  });
}

function applyTypedSize() {
  const { width, height } = sizeFields();
  applySize(Number(width.value) || 0, Number(height.value) || 0);
}

function keepTypedRatio(event) {
  if (!session.ratio) {
    return;
  }

  const { width, height } = sizeFields();
  const [across, down] = session.ratio;
  const typed = Number(event.target.value) || 0;

  if (event.target === width) {
    height.value = Math.round((typed * down) / across);
    return;
  }

  width.value = Math.round((typed * across) / down);
}

runActionsOf(toolbar, TOOLBAR_ACTIONS);
runActionsOf(sizeBadge, BADGE_ACTIONS);
runActionsOf(sizePanel, SIZE_ACTIONS);
runActionsOf(document.querySelector("#copied-card"), CARD_ACTIONS);

[toolbar, sizeBadge].forEach((panel) => {
  panel.addEventListener("pointerover", (event) => showTip(event.target.closest("button")));
  panel.addEventListener("pointerleave", hideTip);
});

sizePanel.addEventListener("input", keepTypedRatio);

sizePanel.addEventListener("keydown", (event) => {
  const act = SIZE_KEYS[event.key];

  if (act && event.target.matches("input")) {
    event.preventDefault();
    act();
  }
});

document.querySelector("#start").addEventListener("click", startCapture);
stage.addEventListener("contextmenu", (event) => event.preventDefault());
