export const FULL_TURN = 2 * Math.PI;

export const fontOf = (size, weight = 500) => `${weight} ${size}px Figtree, "Segoe UI", system-ui, sans-serif`;

export function newCanvas(width, height) {
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width));
  canvas.height = Math.max(1, Math.round(height));

  return canvas;
}

const ruler = newCanvas(1, 1).getContext("2d");

export function textWidth(text, size, weight) {
  ruler.font = fontOf(size, weight);

  return ruler.measureText(text).width;
}

export function isolated(context, paint) {
  context.save();
  paint();
  context.restore();
}

export function roundedPath(context, { x, y, width, height }, radius) {
  context.beginPath();
  context.roundRect(x, y, width, height, radius);
}

export function fillRounded(context, area, radius, color) {
  roundedPath(context, area, radius);
  context.fillStyle = color;
  context.fill();
}

export function strokeRounded(context, area, radius, color, width) {
  roundedPath(context, area, radius);
  context.strokeStyle = color;
  context.lineWidth = width;
  context.stroke();
}

export function strokeLines(context, lines, color, width) {
  context.strokeStyle = color;
  context.lineWidth = width;
  context.beginPath();

  lines.forEach(([first, ...others]) => {
    context.moveTo(...first);
    others.forEach((point) => context.lineTo(...point));
  });

  context.stroke();
}
