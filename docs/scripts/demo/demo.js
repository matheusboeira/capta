import "./keyboard.js";
import "./panels.js";
import "./pointer.js";
import { desktop } from "./desktop.js";
import { placeTyping } from "./typing.js";
import { fitStage, refreshAll, stage } from "./view.js";

export function drawDemo() {
  desktop.paint();
  refreshAll();
}

new ResizeObserver(() => {
  fitStage();
  placeTyping();
}).observe(stage);

document.fonts.ready.then(drawDemo);
