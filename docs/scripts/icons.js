const SHAPES = {
  select: '<path d="M6 3.5V19l4-4 2.8 6 2.6-1.2L12.6 14H18Z"/>',
  pen: '<path d="M4 20v-4L15 5l4 4L8 20Z M4 16l4 4 M12.5 7.5l4 4"/>',
  line: '<path d="M5 19 19 5"/>',
  arrow: '<path d="M5 19 18 6 M9 6h9v9"/>',
  rectangle: '<rect x="4" y="5" width="16" height="14" rx="2.5"/>',
  ellipse: '<ellipse cx="12" cy="12" rx="8.5" ry="7"/>',
  marker: '<path d="M11 3.8l7.6 3.5-4.2 9.1-7.6-3.5Z M6.8 12.9l.1 3.8L5.4 20h5.3l.6-1.3 3.1-2.3"/>',
  pixelate: '<rect x="4" y="4" width="16" height="16" rx="2.5"/><path d="M9.5 4v16M14.5 4v16M4 9.5h16M4 14.5h16"/>',
  text: '<path d="M6 7V5h12v2 M12 5v14 M9.5 19h5"/>',
  badge: '<circle cx="12" cy="12" r="9"/><path d="M10.5 9.5 12.5 8v8"/>',
  undo: '<path d="M9 14 5 10l4-4 M5 10h10c2.5 0 4.5 2 4.5 4.5S17.5 19 15 19h-4"/>',
  redo: '<path d="M15 14l4-4-4-4 M19 10H9c-2.5 0-4.5 2-4.5 4.5S6.5 19 9 19h4"/>',
  scroll: '<path d="M8 8l4-4 4 4 M8 16l4 4 4-4"/><circle cx="12" cy="12" r="1.5"/>',
  record: '<rect x="3" y="6.5" width="12.5" height="11" rx="2.5"/><path d="M15.5 10.5 21 7.5v9l-5.5-3"/>',
  copyText: '<path d="M4 8V4h4 M16 4h4v4 M20 16v4h-4 M8 20H4v-4 M8 9.5h8 M8 14.5h5"/>',
  pin: '<path d="M8.5 3h7 M10 3v6l-3.5 4.5h11L14 9V3Z M12 13.5V21"/>',
  save: '<path d="M4 4h12l4 4v12H4Z M8 4v4h7V4"/><circle cx="12" cy="14.5" r="2.5"/>',
  copy: '<path d="M16 8V4H4v12h4"/><rect x="8" y="8" width="12" height="12" rx="2"/>',
  close: '<path d="M6 6l12 12M18 6 6 18"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  spotlight:
    '<rect x="7" y="8" width="10" height="8" rx="2"/><path d="M12 3v2M12 19v2M2.5 12h2M19.5 12h2M4.5 4.5l1 1M19.5 4.5l-1 1M4.5 19.5l1-1M19.5 19.5l-1-1"/>',
  blur: '<path d="M16.91 10.56A6 6 0 1 1 7.09 10.56L12 3.5Z M11.48 16.95A3 3 0 0 1 9.05 14.52"/>',
  background: '<rect x="3.5" y="3.5" width="17" height="17" rx="3"/><path d="M8 8.5h8M12 8.5V16"/>',
  trash: '<path d="M5 7h14M9.5 7V4.5h5V7M7 7l1 13h8l1-13"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  unlock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V7.5a4 4 0 0 1 7.78-1.3"/>',
  chevron: '<path d="M7 9.5l5 5 5-5"/>',
  speaker:
    '<path d="M3.5 9.5H7l4.5-4v13L7 14.5H3.5Z M14.95 9.11a4.5 4.5 0 0 1 0 5.78 M17.82 6.31a8.5 8.5 0 0 1 0 11.38"/>',
  microphone: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0 M12 17.5V21"/>',
};

export const shapeOf = (name) => SHAPES[name];

export const icon = (name, classes = "") =>
  `<svg class="${classes}" viewBox="0 0 24 24" aria-hidden="true">${shapeOf(name)}</svg>`;
