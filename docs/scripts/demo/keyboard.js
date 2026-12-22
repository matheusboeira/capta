import {
  announceAppOnly,
  cancelCapture,
  chooseTool,
  copy,
  copyText,
  deletePicked,
  nudge,
  pin,
  redo,
  save,
  startCapture,
  stepOut,
  undo,
} from "./actions.js";
import { duplicatePicked, isPickedInHand, session } from "./session.js";
import { TOOLS } from "./texts.js";
import { refreshTools } from "./view.js";

const DUPLICATE_STEP = { x: 8, y: 8 };
const FIELDS = "input, #key-tester, #size-panel";
const ARROWS = {
  arrowleft: { x: -1, y: 0 },
  arrowright: { x: 1, y: 0 },
  arrowup: { x: 0, y: -1 },
  arrowdown: { x: 0, y: 1 },
};

const always = () => true;
const isSelecting = () => session.tool === "select";

const toolKeys = Object.entries(TOOLS).map(([tool, { key }]) => [key.toLowerCase(), { run: () => chooseTool(tool) }]);
const arrowKeys = Object.entries(ARROWS).map(([key, direction]) => [
  key,
  { run: (event) => nudge(direction, event.shiftKey) },
]);

const EDITING_KEYS = {
  ...Object.fromEntries([...toolKeys, ...arrowKeys]),
  escape: { run: stepOut },
  enter: { run: copy },
  f: { run: pin },
  g: { run: announceAppOnly },
  delete: { run: deletePicked, when: isPickedInHand },
  backspace: { run: deletePicked, when: isPickedInHand },
  "ctrl+c": { run: copy },
  "ctrl+shift+c": { run: copyText },
  "ctrl+s": { run: save },
  "ctrl+z": { run: undo },
  "ctrl+y": { run: redo },
  "ctrl+a": { run: selectAll, when: isSelecting },
  "ctrl+d": { run: duplicate, when: isPickedInHand },
};

const PHASE_KEYS = {
  idle: { "ctrl+shift+s": { run: startCapture } },
  picking: { "ctrl+shift+s": { run: () => {} }, escape: { run: cancelCapture } },
  editing: { "ctrl+shift+s": { run: () => {} }, ...EDITING_KEYS },
};

function selectAll() {
  session.picked = [...session.drawings.keys()];
  refreshTools();
}

function duplicate() {
  duplicatePicked(DUPLICATE_STEP);
  refreshTools();
}

function commandOf(event) {
  const key = event.key.toLowerCase();
  const commands = PHASE_KEYS[session.phase];

  if (event.altKey) {
    return undefined;
  }

  if (event.ctrlKey) {
    return commands[event.shiftKey ? `ctrl+shift+${key}` : `ctrl+${key}`];
  }

  return commands[key];
}

document.addEventListener("keydown", (event) => {
  if (event.target.closest?.(FIELDS)) {
    return;
  }

  const { run, when = always } = commandOf(event) ?? { when: () => false };

  if (when()) {
    event.preventDefault();
    run(event);
  }
});
