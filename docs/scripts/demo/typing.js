import { COLORS, textSizeOf } from "./drawings.js";
import { addDrawings, session } from "./session.js";
import { currentScale, refreshTools, stage } from "./view.js";

const SMALLEST_WIDTH = 80;

const field = document.querySelector("#typing");

let place = null;

export function startTyping(at) {
  finishTyping();
  place = at;
  field.value = "";
  field.style.display = "block";
  placeTyping();
  setTimeout(() => field.focus({ preventScroll: true }));
}

export function placeTyping() {
  if (!place) {
    return;
  }

  const { color, size } = session.styles.text;
  const { area } = session;
  const scale = currentScale();
  const height = textSizeOf(size) * scale;

  Object.assign(field.style, {
    left: `${place.x * scale}px`,
    top: `${place.y * scale - height * 1.05}px`,
    width: `${Math.max(SMALLEST_WIDTH, (area.x + area.width - place.x) * scale - 4)}px`,
    height: `${height * 1.35}px`,
    fontSize: `${height}px`,
    color: COLORS[color],
  });
}

export function finishTyping() {
  if (!place) {
    return;
  }

  const at = place;
  const words = field.value.trim();
  leaveField();

  if (words) {
    addDrawings({ kind: "text", ...session.styles.text, at, words });
  }

  refreshTools();
}

export function dropTyping() {
  if (!place) {
    return;
  }

  leaveField();
  refreshTools();
}

function leaveField() {
  place = null;
  field.style.display = "none";
  stage.focus({ preventScroll: true });
}

const KEYS = { Enter: finishTyping, Escape: dropTyping };

field.addEventListener("keydown", (event) => {
  const act = KEYS[event.key];

  if (act) {
    event.preventDefault();
    act();
  }
});

field.addEventListener("blur", () => {
  setTimeout(() => {
    if (document.activeElement !== field) {
      finishTyping();
    }
  });
});
