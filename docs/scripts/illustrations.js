import { COLORS } from "./demo/drawings.js";
import { shapeOf } from "./icons.js";
import { translate } from "./language.js";

const PAGE_LINES = [150, 120, 160, 100, 140, 130, 90];
const COLUMN_LINES = [36, 28, 40, 24, 34, 30, 38, 22, 32, 26];
const MOSAIC_SHADES = ["#c9ccd3", "#b3b8c2", "#d8dbe0", "#a7adb8", "#cfd2d8"];
const MOSAIC_COLUMNS = 9;
const MOSAIC_BLOCK = 14;
const FILM_PICTURES = 8;

const lines = (widths, { x, y, gap, height }) =>
  widths
    .map(
      (width, index) =>
        `<rect x="${x}" y="${y + index * gap}" width="${width}" height="${height}" rx="${height / 2}"/>`,
    )
    .join("");

const swatches = () =>
  COLORS.map(
    (color, index) =>
      `<circle cx="${70 + index * 18}" cy="159" r="5.5" fill="${color}" stroke="rgba(255,255,255,.3)"/>`,
  ).join("");

const mosaic = () =>
  Array.from({ length: 2 * MOSAIC_COLUMNS }, (_, index) => {
    const x = 46 + (index % MOSAIC_COLUMNS) * MOSAIC_BLOCK;
    const y = 94 + Math.floor(index / MOSAIC_COLUMNS) * MOSAIC_BLOCK;
    const shade = MOSAIC_SHADES[(index * 7) % MOSAIC_SHADES.length];

    return `<rect x="${x}" y="${y}" width="${MOSAIC_BLOCK}" height="${MOSAIC_BLOCK}" fill="${shade}"/>`;
  }).join("");

const film = () =>
  Array.from(
    { length: FILM_PICTURES },
    (_, index) => `<rect x="${46 + index * 28.5}" y="116" width="27" height="20" rx="2" fill="#3a4150"/>`,
  ).join("");

const smallIcon = (name, x, y) => `<g transform="translate(${x} ${y}) scale(.6)">${shapeOf(name)}</g>`;

export const ILLUSTRATIONS = {
  capture: () => `
    <svg viewBox="0 0 320 180">
      <rect x="24" y="22" width="272" height="150" rx="8" fill="#f4f5f7"/>
      <rect x="24" y="22" width="272" height="20" rx="8" fill="#e6e8ec"/>
      <rect x="40" y="56" width="70" height="96" rx="6" fill="#fff" stroke="#e1e4e9"/>
      <rect x="124" y="56" width="70" height="44" rx="6" fill="#fff" stroke="#e1e4e9"/>
      <rect x="124" y="108" width="70" height="44" rx="6" fill="#fff" stroke="#e1e4e9"/>
      <rect x="208" y="56" width="72" height="96" rx="6" fill="#fff" stroke="#e1e4e9"/>
      <rect x="134" y="68" width="40" height="6" rx="3" fill="#c7ccd4"/>
      <rect x="134" y="80" width="28" height="5" rx="2.5" fill="#dde0e5"/>
      <rect x="123" y="55" width="72" height="46" rx="6" fill="rgba(59,130,246,.08)" stroke="#3b82f6" stroke-width="2" stroke-dasharray="5 4"/>
      <path d="M111 78h12M195 78h12M159 101v6" stroke="#f97316" stroke-width="1.6"/>
      <rect x="104" y="62" width="26" height="14" rx="4" fill="#1f1f1f"/>
      <text x="117" y="72.5" font-size="9" fill="#fff" text-anchor="middle">14</text>
      <rect x="192" y="62" width="26" height="14" rx="4" fill="#1f1f1f"/>
      <text x="205" y="72.5" font-size="9" fill="#fff" text-anchor="middle">14</text>
      <path d="M176 92v13l3.6-3.6 2.4 5.4 2.3-1-2.4-5.3h5Z" fill="#fff" stroke="#111" stroke-width="1.2" stroke-linejoin="round"/>
    </svg>`,

  draw: () => `
    <svg viewBox="0 0 320 180">
      <rect x="30" y="20" width="260" height="92" rx="6" fill="#f4f5f7"/>
      <rect x="48" y="38" width="150" height="8" rx="4" fill="#c7ccd4"/>
      <rect x="48" y="56" width="190" height="8" rx="4" fill="#d6dae0"/>
      <rect x="48" y="74" width="120" height="8" rx="4" fill="#d6dae0"/>
      <rect x="44" y="52" width="150" height="16" fill="#fdd835" opacity=".45"/>
      <path d="M262 92 214 62" stroke="#e53935" stroke-width="4" stroke-linecap="round"/>
      <path d="M206 57l17 1.5-7.5 11.2Z" fill="#e53935"/>
      <circle cx="252" cy="38" r="11" fill="#e53935"/>
      <text x="252" y="42.5" font-size="12" font-weight="800" fill="#fff" text-anchor="middle">1</text>
      <rect x="54" y="120" width="212" height="50" rx="12" fill="#1f1f1f"/>
      <g fill="none" stroke="#c3c3c3" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
        <path d="M66 138v-3l8-8 3 3-8 8Z"/>
        <path d="M88 138l10-10M92 128h6v6"/>
        <rect x="110" y="128" width="11" height="10" rx="2"/>
        <path d="M136 127.5l5.5 2.5-3 6.5-5.5-2.5Z"/>
      </g>
      <circle cx="161" cy="133" r="9" fill="rgba(59,130,246,.25)"/>
      <path d="M156 138l10-10M160 128h6v6" stroke="#93c5fd" stroke-width="1.6" fill="none" stroke-linecap="round"/>
      <path d="M62 148h196" stroke="#333"/>
      <g>${swatches()}</g>
      <circle cx="70" cy="159" r="8" fill="none" stroke="#93c5fd" stroke-width="1.5"/>
      <circle cx="210" cy="159" r="2" fill="#c3c3c3"/>
      <circle cx="226" cy="159" r="3.5" fill="#c3c3c3"/>
      <circle cx="245" cy="159" r="5" fill="#c3c3c3"/>
    </svg>`,

  hide: () => `
    <svg viewBox="0 0 320 180">
      <rect x="30" y="22" width="260" height="136" rx="8" fill="#f4f5f7"/>
      <text x="48" y="52" font-size="12" fill="#3a3f47">Ana Souza</text>
      <rect x="44" y="62" width="128" height="20" rx="6" fill="rgba(156,77,224,.06)" stroke="#9c4de0" stroke-width="1.6" stroke-dasharray="4 4"/>
      <text x="50" y="76" font-size="12" fill="#3a3f47">${translate({ pt: "ana@exemplo.com", en: "ana@example.com" })}</text>
      <g>${mosaic()}</g>
      <text x="186" y="112" font-size="11" fill="#6b7280">CPF</text>
      <rect x="44" y="132" width="96" height="8" rx="4" fill="#d6dae0"/>
      <rect x="186" y="62" width="86" height="26" rx="13" fill="#1f1f1f"/>
      <text x="229" y="79" font-size="10.5" fill="#fff" text-anchor="middle">${translate({ pt: "esconder 2", en: "hide 2" })}</text>
    </svg>`,

  pin: () => `
    <svg viewBox="0 0 320 180">
      <rect x="18" y="18" width="284" height="150" rx="8" fill="#2a2f39"/>
      <rect x="18" y="18" width="284" height="20" rx="8" fill="#323844"/>
      <rect x="34" y="54" width="120" height="8" rx="4" fill="#4a5161"/>
      <rect x="34" y="70" width="160" height="8" rx="4" fill="#3d4350"/>
      <rect x="34" y="86" width="90" height="8" rx="4" fill="#3d4350"/>
      <rect x="34" y="118" width="140" height="8" rx="4" fill="#3d4350"/>
      <g filter="url(#pin-shadow)">
        <rect x="150" y="62" width="140" height="92" rx="2" fill="#fff"/>
      </g>
      <defs>
        <filter id="pin-shadow" x="-30%" y="-30%" width="160%" height="170%">
          <feDropShadow dx="0" dy="8" stdDeviation="8" flood-opacity=".5"/>
        </filter>
      </defs>
      <rect x="150" y="62" width="140" height="92" fill="none" stroke="#3b82f6" stroke-opacity=".6"/>
      <rect x="162" y="96" width="70" height="7" rx="3.5" fill="#c7ccd4"/>
      <rect x="162" y="110" width="100" height="7" rx="3.5" fill="#dde0e5"/>
      <path d="M168 140 214 124" stroke="#e53935" stroke-width="3" stroke-linecap="round"/>
      <rect x="208" y="68" width="76" height="20" rx="10" fill="rgba(31,31,31,.85)"/>
      <g fill="none" stroke="#ddd" stroke-width="1.4" stroke-linecap="round">
        <path d="M216 82v-2l5-5 2 2-5 5Z"/>
        <rect x="232" y="74" width="7" height="7" rx="1.5"/>
        <path d="M247 78h.1M250 78h.1M253 78h.1"/>
        <path d="M262 78h5M273 75l5 5M278 75l-5 5"/>
      </g>
    </svg>`,

  scroll: () => `
    <svg viewBox="0 0 320 180">
      <rect x="20" y="16" width="200" height="150" rx="8" fill="#f4f5f7"/>
      <g fill="#d6dae0">${lines(PAGE_LINES, { x: 36, y: 30, gap: 18, height: 7 })}</g>
      <rect x="28" y="56" width="184" height="78" fill="none" stroke="#3b82f6" stroke-width="1.6"/>
      <rect x="232" y="16" width="70" height="150" rx="8" fill="#1f1f1f"/>
      <rect x="240" y="24" width="54" height="134" rx="4" fill="#2a2a2a"/>
      <g fill="#555">${lines(COLUMN_LINES, { x: 246, y: 30, gap: 11, height: 4 })}</g>
      <rect x="243" y="118" width="48" height="32" rx="3" fill="none" stroke="#3b82f6" stroke-width="1.5"/>
      <rect x="62" y="142" width="116" height="20" rx="10" fill="#1f1f1f"/>
      <circle cx="76" cy="152" r="4" fill="#ef4444"/>
      <text x="122" y="156" font-size="10.5" fill="#fff" text-anchor="middle">${translate({ pt: "Parar · 3 840 px", en: "Stop · 3,840 px" })}</text>
    </svg>`,

  bend: () => `
    <svg viewBox="0 0 320 180">
      <rect x="24" y="18" width="272" height="144" rx="8" fill="#f4f5f7"/>
      <rect x="196" y="112" width="84" height="34" rx="8" fill="#1e88e5"/>
      <rect x="210" y="125" width="56" height="8" rx="4" fill="#fff"/>
      <rect x="44" y="140" width="96" height="8" rx="4" fill="#d6dae0"/>
      <path d="M52 120Q110 20 176 92" fill="none" stroke="#e53935" stroke-width="4"/>
      <path d="M49 125.2 50.9 107.9 63.1 114.9ZM180 96.4 164 89.3 174.4 79.9Z" fill="#e53935"/>
      <circle cx="112" cy="63" r="5" fill="#fff" stroke="#3b82f6" stroke-width="2"/>
      <path d="M225.5 62 250.5 62 238 100Z" fill="#e53935"/>
      <circle cx="238" cy="54" r="14.5" fill="#e53935"/>
      <text x="238" y="59.5" font-size="15" font-weight="800" fill="#fff" text-anchor="middle">1</text>
    </svg>`,

  reopen: () => `
    <svg viewBox="0 0 320 180">
      <rect x="18" y="18" width="284" height="146" rx="8" fill="#1f1f1f"/>
      <g fill="#3a4150">
        <rect x="30" y="30" width="60" height="36" rx="4"/>
        <rect x="30" y="73" width="60" height="36" rx="4"/>
        <rect x="30" y="116" width="60" height="36" rx="4"/>
      </g>
      <path d="M42 100 66 84" stroke="#e53935" stroke-width="2.5" stroke-linecap="round"/>
      <rect x="28" y="71" width="64" height="40" rx="5" fill="none" stroke="#3b82f6" stroke-width="2"/>
      <rect x="106" y="30" width="184" height="122" rx="4" fill="#f4f5f7"/>
      <g fill="#d6dae0">${lines([110, 140, 90], { x: 120, y: 44, gap: 16, height: 8 })}</g>
      <path d="M142 134 222 96" stroke="#e53935" stroke-width="4" stroke-linecap="round"/>
      <path d="M234 90.5 216.5 91 223.5 105Z" fill="#e53935"/>
      <rect x="132" y="82" width="110" height="62" rx="3" fill="none" stroke="#3b82f6" stroke-width="1.4" stroke-dasharray="4 3"/>
      <g fill="#fff" stroke="#3b82f6" stroke-width="2">
        <circle cx="142" cy="134" r="4.5"/>
        <circle cx="186" cy="113" r="4.5"/>
        <circle cx="232" cy="91.5" r="4.5"/>
      </g>
    </svg>`,

  record: () => `
    <svg viewBox="0 0 320 180">
      <rect x="20" y="14" width="280" height="152" rx="8" fill="#f4f5f7"/>
      <g fill="#d6dae0">${lines([120, 170, 90], { x: 58, y: 40, gap: 20, height: 8 })}</g>
      <rect x="44" y="26" width="232" height="84" fill="none" stroke="#ef4444" stroke-width="2"/>
      <circle cx="214" cy="80" r="13" fill="rgba(253,216,53,.55)"/>
      <path d="M212 76v13l3.6-3.6 2.4 5.4 2.3-1-2.4-5.3h5Z" fill="#fff" stroke="#111" stroke-width="1.2" stroke-linejoin="round"/>
      <rect x="44" y="120" width="232" height="34" rx="17" fill="#1f1f1f"/>
      <rect x="50" y="126" width="64" height="22" rx="11" fill="#dc2626"/>
      <text x="82" y="141" font-size="11" font-weight="600" fill="#fff" text-anchor="middle">${translate({ pt: "Gravar", en: "Record" })}</text>
      <text x="124" y="141" font-size="11" fill="#fff">60 fps</text>
      <text x="172" y="141" font-size="11" fill="#fff">${translate({ pt: "Nítido", en: "Sharp" })}</text>
      <g class="strokes" color="#93c5fd">
        ${smallIcon("speaker", 212, 129.5)}
        ${smallIcon("microphone", 234, 129.5)}
        ${smallIcon("lock", 254, 129.5)}
      </g>
    </svg>`,

  edit: () => `
    <svg viewBox="0 0 320 180">
      <rect x="30" y="12" width="260" height="156" rx="10" fill="#1f1f1f"/>
      <rect x="66" y="22" width="188" height="82" rx="3" fill="#3a4150"/>
      <g fill="#4d566a">${lines([70, 100, 54], { x: 80, y: 36, gap: 16, height: 8 })}</g>
      <path d="M226 88 194 62" stroke="#e53935" stroke-width="4" stroke-linecap="round"/>
      <path d="M185 54.5 201.5 58 192.5 69Z" fill="#e53935"/>
      ${film()}
      <rect x="46" y="116" width="30" height="20" fill="rgba(31,31,31,.7)"/>
      <rect x="238" y="116" width="36" height="20" fill="rgba(31,31,31,.7)"/>
      <rect x="77" y="115" width="160" height="22" rx="4" fill="none" stroke="#3b82f6" stroke-width="2"/>
      <rect x="74" y="114" width="7" height="24" rx="3" fill="#3b82f6"/>
      <rect x="233" y="114" width="7" height="24" rx="3" fill="#3b82f6"/>
      <rect x="126" y="145" width="76" height="14" rx="7" fill="#e53935"/>
      <text x="177" y="155.5" font-size="9.5" font-weight="600" fill="#fff" text-anchor="middle">${translate({ pt: "Seta", en: "Arrow" })}</text>
      <path d="M152 110v52" stroke="#fff" stroke-width="2" stroke-linecap="round"/>
      <circle cx="152" cy="110" r="3.5" fill="#fff"/>
    </svg>`,
};
