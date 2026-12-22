import { textWidth } from "./canvas.js";
import { desktop } from "./desktop.js";
import { contains, encloses } from "./geometry.js";

const PRIVATE_PATTERNS = [/[\w.+-]+@[\w-]+\.[\w.]+/, /\(\d{2}\)\s?\d{4,5}-\d{4}/];
const LINE_REACH = 6;

export function textIn(area) {
  const middleOf = ({ x, y, width, height }) => ({ x: x + width / 2, y: y + height / 2 });
  const inside = desktop.texts.filter((piece) => contains(area, middleOf(piece))).sort((one, other) => one.y - other.y);
  const lines = [];

  inside.forEach((piece) => {
    const line = lines.find(([first]) => Math.abs(first.y - piece.y) < LINE_REACH);
    line ? line.push(piece) : lines.push([piece]);
  });

  return lines.map(joined).join("\n");
}

export function privateDetailsIn(area) {
  return desktop.texts
    .flatMap((piece) => PRIVATE_PATTERNS.map((pattern) => detailOf(piece, piece.text.match(pattern))))
    .filter((detail) => detail && encloses(area, detail.area));
}

function joined(line) {
  return line
    .sort((one, other) => one.x - other.x)
    .map((piece) => piece.text)
    .join("  ");
}

function detailOf(piece, match) {
  if (!match) {
    return null;
  }

  const before = textWidth(piece.text.slice(0, match.index), piece.size, piece.weight);
  const width = textWidth(match[0], piece.size, piece.weight);

  return {
    name: piece.text + match.index,
    area: { x: piece.x + before - 3, y: piece.y - 1, width: width + 6, height: piece.size + 6 },
  };
}
