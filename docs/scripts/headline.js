const SELECTION_MARGIN = { across: 0.4, down: 0.2 };

const headline = document.querySelector("#headline");
const snaps = headline.querySelectorAll(".snap");

export function measureHeadline() {
  snaps.forEach((snap) => {
    snap.querySelector(".size").textContent = snap.offsetWidth > 0 ? sizeOf(snap) : "";
  });
}

function sizeOf(snap) {
  const density = window.devicePixelRatio || 1;
  const letter = parseFloat(getComputedStyle(snap).fontSize);
  const width = Math.round((snap.offsetWidth + SELECTION_MARGIN.across * letter) * density);
  const height = Math.round((snap.offsetHeight + SELECTION_MARGIN.down * letter) * density);

  return `${width} × ${height}`;
}

function replay() {
  headline.getAnimations({ subtree: true }).forEach((animation) => {
    animation.currentTime = 0;
    animation.play();
  });
}

headline.addEventListener("mouseenter", replay);
new ResizeObserver(measureHeadline).observe(headline);
