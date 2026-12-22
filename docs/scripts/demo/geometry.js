export const SCREEN = { x: 0, y: 0, width: 960, height: 540 };

export const clamp = (value, lowest, highest) => Math.max(lowest, Math.min(highest, value));

export const distance = (from, to) => Math.hypot(to.x - from.x, to.y - from.y);

export const stepBetween = (from, to) => ({ x: to.x - from.x, y: to.y - from.y });

export const shifted = (place, step) => ({ ...place, x: place.x + step.x, y: place.y + step.y });

export const contains = (area, point, margin = 0) =>
  point.x >= area.x - margin &&
  point.y >= area.y - margin &&
  point.x <= area.x + area.width + margin &&
  point.y <= area.y + area.height + margin;

export const encloses = (outer, inner) =>
  contains(outer, inner) && contains(outer, { x: inner.x + inner.width, y: inner.y + inner.height });

export const touches = (one, other) =>
  one.x < other.x + other.width &&
  one.x + one.width > other.x &&
  one.y < other.y + other.height &&
  one.y + one.height > other.y;

export const grown = (area, margin) => ({
  x: area.x - margin,
  y: area.y - margin,
  width: area.width + 2 * margin,
  height: area.height + 2 * margin,
});

export function areaBetween(from, to) {
  const x = Math.max(0, Math.min(from.x, to.x));
  const y = Math.max(0, Math.min(from.y, to.y));
  const right = Math.min(SCREEN.width, Math.max(from.x, to.x));
  const bottom = Math.min(SCREEN.height, Math.max(from.y, to.y));

  return { x, y, width: right - x, height: bottom - y };
}

export function areaAround(areas) {
  const x = Math.min(...areas.map((area) => area.x));
  const y = Math.min(...areas.map((area) => area.y));
  const right = Math.max(...areas.map((area) => area.x + area.width));
  const bottom = Math.max(...areas.map((area) => area.y + area.height));

  return { x, y, width: right - x, height: bottom - y };
}
