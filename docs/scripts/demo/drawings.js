import { FULL_TURN, fillRounded, fontOf, isolated, newCanvas, roundedPath, textWidth } from "./canvas.js";
import { PICTURE_SCALE, desktop } from "./desktop.js";
import { areaAround, areaBetween, contains, distance, grown, shifted } from "./geometry.js";

export const COLORS = ["#E53935", "#FDD835", "#43A047", "#1E88E5", "#9C4DE0", "#FFFFFF", "#000000"];
const THICKNESSES = [2, 4, 8];

const LIGHT_COLORS = [1, 5];
const TEXT_WEIGHT = 700;
const MOSAIC_BLOCKS = [5, 8, 13];
const BLUR_RADII = [4, 8, 16];
const EIGHTH_TURN = Math.PI / 4;
const PLACES = ["from", "to", "at", "area"];

export const textSizeOf = (size) => 14 + size * 5;

const badgeRadiusOf = (size) => 10 + size * 3;
const inkOver = (color) => (LIGHT_COLORS.includes(color) ? "#111" : "#fff");

const stroke = {
  start: (from) => ({ points: [from] }),
  follow: (drawing, from, to) => ({ ...drawing, points: [...drawing.points, to] }),
  isWorthKeeping: () => true,
  bounds: ({ points, size }) => grown(areaAround(points.map(asArea)), THICKNESSES[size]),
  draw(context, { points }) {
    const [first, ...others] = points;
    context.beginPath();
    context.moveTo(first.x, first.y);
    others.forEach((point) => context.lineTo(point.x, point.y));

    if (others.length === 0) {
      context.lineTo(first.x + 0.1, first.y);
    }

    context.stroke();
  },
};

const marker = {
  ...stroke,
  bounds: ({ points, size }) => grown(areaAround(points.map(asArea)), THICKNESSES[size] * 1.5 + 4),
  draw(context, drawing) {
    isolated(context, () => {
      context.globalAlpha = 0.42;
      context.lineWidth = THICKNESSES[drawing.size] * 3 + 8;
      context.lineCap = "butt";
      stroke.draw(context, drawing);
    });
  },
};

const span = (regular, draw) => ({
  start: (from) => ({ from, to: from }),
  follow: (drawing, from, to, isRegular) => ({ ...drawing, to: isRegular ? regular(from, to) : to }),
  isWorthKeeping: ({ from, to }) => distance(from, to) > 2,
  bounds: ({ from, to, size }) => grown(areaBetween(from, to), THICKNESSES[size] + 4),
  draw,
});

const line = span(straightened, (context, { from, to }) => drawLine(context, from, to));

const arrow = span(straightened, (context, { from, to, size }) => {
  if (distance(from, to) < 2) {
    return;
  }

  const angle = Math.atan2(to.y - from.y, to.x - from.x);
  const length = THICKNESSES[size] * 3 + 9;
  const corners = [behind(to, angle - 0.45, length), behind(to, angle + 0.45, length)];

  context.beginPath();
  context.moveTo(to.x, to.y);
  corners.forEach((corner) => context.lineTo(corner.x, corner.y));
  context.closePath();
  context.fill();
  drawLine(context, from, behind(to, angle, length * 0.7));
});

const rectangle = span(squared, (context, { from, to }) => {
  roundedPath(context, areaBetween(from, to), 2);
  context.stroke();
});

const ellipse = span(squared, (context, { from, to }) => {
  const { x, y, width, height } = areaBetween(from, to);
  context.beginPath();
  context.ellipse(x + width / 2, y + height / 2, width / 2, height / 2, 0, 0, FULL_TURN);
  context.stroke();
});

const badge = {
  bounds: ({ at, size }) => grown(asArea(at), badgeRadiusOf(size)),
  draw(context, { at, size, color }, number) {
    const radius = badgeRadiusOf(size);

    isolated(context, () => {
      context.beginPath();
      context.arc(at.x, at.y, radius, 0, FULL_TURN);
      context.fill();
      context.font = fontOf(radius * 1.1, 800);
      context.fillStyle = inkOver(color);
      context.textAlign = "center";
      context.textBaseline = "middle";
      context.fillText(String(number), at.x, at.y + 1);
    });
  },
};

const text = {
  bounds({ at, size, words }) {
    const height = textSizeOf(size);

    return { x: at.x - 6, y: at.y - height, width: textWidth(words, height, TEXT_WEIGHT) + 12, height: height * 1.35 };
  },
  draw(context, { at, size, color, words, hasBackground }) {
    const height = textSizeOf(size);

    if (hasBackground) {
      const width = textWidth(words, height, TEXT_WEIGHT) + 12;
      fillRounded(context, { x: at.x - 6, y: at.y - height * 0.95, width, height: height * 1.3 }, 5, COLORS[color]);
      context.fillStyle = inkOver(color);
    }

    context.font = fontOf(height, TEXT_WEIGHT);
    context.fillText(words, at.x, at.y);
  },
};

const effect = (pictureOf, isSmooth) => ({
  start: (from) => ({ area: areaBetween(from, from) }),
  follow: (drawing, from, to) => ({ ...drawing, area: areaBetween(from, to) }),
  isWorthKeeping: ({ area }) => area.width > 3 && area.height > 3,
  bounds: ({ area }) => area,
  pictureOf,
  draw(context, { area, picture }) {
    if (!picture) {
      return;
    }

    isolated(context, () => {
      context.imageSmoothingEnabled = isSmooth;
      context.drawImage(picture, area.x, area.y, area.width, area.height);
    });
  },
});

const hidden = {
  bounds: ({ area }) => area,
  draw: (context, { area, fill }) => fillRounded(context, area, 3, fill),
};

const KINDS = {
  pen: stroke,
  marker,
  line,
  arrow,
  rectangle,
  ellipse,
  badge,
  text,
  pixelate: effect(mosaicOf, false),
  blur: effect(blurOf, true),
  spotlight: effect(() => null, false),
  hidden,
};

export const startDrawing = (kind, style, from) => ({ kind, ...style, ...KINDS[kind].start(from) });

export const followPointer = (drawing, from, to, isRegular) => KINDS[drawing.kind].follow(drawing, from, to, isRegular);

export const isWorthKeeping = (drawing) => KINDS[drawing.kind].isWorthKeeping(drawing);

export const boundsOf = (drawing) => KINDS[drawing.kind].bounds(drawing);

export function withPicture(drawing) {
  const { pictureOf } = KINDS[drawing.kind];

  return pictureOf ? { ...drawing, picture: pictureOf(drawing) } : drawing;
}

export function movedDrawing(drawing, step) {
  const places = PLACES.filter((name) => drawing[name]).map((name) => [name, shifted(drawing[name], step)]);
  const points = drawing.points?.map((point) => shifted(point, step));

  return withPicture({ ...drawing, ...Object.fromEntries(places), points });
}

export function restyledDrawing(drawing, property, value) {
  const hasNoColor = Boolean(KINDS[drawing.kind].pictureOf) || drawing.kind === "hidden";
  const isIgnored = (property === "color" && hasNoColor) || (property === "hasBackground" && drawing.kind !== "text");

  return isIgnored ? drawing : withPicture({ ...drawing, [property]: value });
}

export function topmostAt(drawings, point) {
  return drawings.findLastIndex((drawing) => contains(boundsOf(drawing), point));
}

export function paintDrawings(context, drawings, area) {
  const badges = drawings.filter((drawing) => drawing.kind === "badge");
  const spotlights = drawings.filter(({ kind, area }) => kind === "spotlight" && area.width > 1 && area.height > 1);

  drawings.forEach((drawing) => {
    context.strokeStyle = context.fillStyle = COLORS[drawing.color] ?? COLORS[0];
    context.lineWidth = THICKNESSES[drawing.size] ?? THICKNESSES[0];
    context.lineCap = context.lineJoin = "round";
    KINDS[drawing.kind].draw(context, drawing, badges.indexOf(drawing) + 1);
  });

  if (spotlights.length > 0) {
    darkenAround(context, area, spotlights);
  }
}

export function flatColorOf(area) {
  const context = newCanvas(1, 1).getContext("2d");
  copyDesktop(context, area, { width: 1, height: 1 });
  const [red, green, blue] = context.getImageData(0, 0, 1, 1).data;

  return `rgb(${red},${green},${blue})`;
}

function asArea(point) {
  return { x: point.x, y: point.y, width: 0, height: 0 };
}

function drawLine(context, from, to) {
  context.beginPath();
  context.moveTo(from.x, from.y);
  context.lineTo(to.x, to.y);
  context.stroke();
}

function behind(point, angle, length) {
  return { x: point.x - length * Math.cos(angle), y: point.y - length * Math.sin(angle) };
}

function straightened(from, to) {
  const angle = Math.round(Math.atan2(to.y - from.y, to.x - from.x) / EIGHTH_TURN) * EIGHTH_TURN;

  return behind(from, angle, -distance(from, to));
}

function squared(from, to) {
  const side = Math.max(Math.abs(to.x - from.x), Math.abs(to.y - from.y));

  return { x: from.x + Math.sign(to.x - from.x) * side, y: from.y + Math.sign(to.y - from.y) * side };
}

function darkenAround(context, area, spotlights) {
  isolated(context, () => {
    context.beginPath();
    context.rect(area.x, area.y, area.width, area.height);

    spotlights.forEach(({ area: { x, y, width, height } }) => {
      context.moveTo(x, y);
      context.lineTo(x, y + height);
      context.lineTo(x + width, y + height);
      context.lineTo(x + width, y);
      context.closePath();
    });

    context.fillStyle = "rgba(0,0,0,.5)";
    context.fill("nonzero");
  });
}

function copyDesktop(context, { x, y, width, height }, { width: columns, height: rows }) {
  const [left, top, right, bottom] = [x, y, width, height].map((value) => value * PICTURE_SCALE);
  context.drawImage(desktop.canvas, left, top, right, bottom, 0, 0, columns, rows);
}

function mosaicOf({ area, size }) {
  const block = MOSAIC_BLOCKS[size];
  const canvas = newCanvas(Math.ceil(area.width / block), Math.ceil(area.height / block));
  const context = canvas.getContext("2d");
  context.imageSmoothingQuality = "high";
  copyDesktop(context, area, canvas);

  return canvas;
}

function blurOf({ area, size }) {
  const radius = BLUR_RADII[size];
  const sharp = newCanvas(area.width * PICTURE_SCALE, area.height * PICTURE_SCALE);
  const blurred = newCanvas(sharp.width, sharp.height);
  const context = blurred.getContext("2d");

  if (!("filter" in context)) {
    return mosaicOf({ area, size });
  }

  copyDesktop(sharp.getContext("2d"), area, sharp);
  context.filter = `blur(${radius}px)`;
  context.drawImage(sharp, -radius * 2, -radius * 2, sharp.width + radius * 4, sharp.height + radius * 4);

  return blurred;
}
