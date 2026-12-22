import { drawDemo } from "./demo/demo.js";
import { drawFeatures } from "./features.js";
import { measureHeadline } from "./headline.js";
import { chooseLanguage, preferredLanguage } from "./language.js";
import { drawNews } from "./news.js";
import { drawShortcuts } from "./shortcuts.js";

const languageButtons = document.querySelectorAll("[data-choose]");

function show(language) {
  chooseLanguage(language);
  languageButtons.forEach((button) => button.setAttribute("aria-pressed", button.dataset.choose === language));
  measureHeadline();
  drawDemo();
  drawFeatures();
  drawShortcuts();
  drawNews();
}

languageButtons.forEach((button) => button.addEventListener("click", () => show(button.dataset.choose)));
show(preferredLanguage());
