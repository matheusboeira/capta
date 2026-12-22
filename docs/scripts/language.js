const STORAGE_KEY = "capta-lang";
const PAGE_LANGUAGES = { pt: "pt-BR", en: "en" };

let current = "pt";

export const translate = (text) => text[current];

export const bilingual = ({ pt, en }) => `<span class="pt">${pt}</span><span class="en">${en}</span>`;

export function chooseLanguage(language) {
  current = language;
  document.documentElement.dataset.language = language;
  document.documentElement.lang = PAGE_LANGUAGES[language];
  keepChoice(language);
}

export function preferredLanguage() {
  const kept = keptChoice();

  if (kept in PAGE_LANGUAGES) {
    return kept;
  }

  return navigator.language.toLowerCase().startsWith("pt") ? "pt" : "en";
}

function keepChoice(language) {
  try {
    localStorage.setItem(STORAGE_KEY, language);
  } catch {
    return;
  }
}

function keptChoice() {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}
