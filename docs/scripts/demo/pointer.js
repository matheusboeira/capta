import { cancelCapture, closeSizePanel, pickAgain, startCapture, stepOut } from "./actions.js";
import { desktop } from "./desktop.js";
import { boundsOf, followPointer, isWorthKeeping, startDrawing, topmostAt, withPicture } from "./drawings.js";
import { SCREEN, areaBetween, clamp, contains, distance, stepBetween, touches } from "./geometry.js";
import {
  addDrawings,
  hasPicked,
  hideDetails,
  keepRatio,
  movePicked,
  remember,
  session,
  visibleDetails,
} from "./session.js";
import { startTyping } from "./typing.js";
import { currentScale, enterPhase, gripAt, pointOf, refreshArea, refreshTools, render, screen } from "./view.js";

const RIGHT_BUTTON = 2;
const DRAG_DISTANCE = 4;
const SMALLEST_SIDE = 6;
const LOCKED_REACH = 6;
const GRIP_INSET = 10;

const pickingArea = (from) => {
  let isDragging = false;

  return {
    move(point) {
      isDragging = isDragging || distance(from, point) * currentScale() > DRAG_DISTANCE;

      if (isDragging) {
        session.area = areaBetween(from, point);
        session.hovered = null;
        refreshArea();
      }
    },
    release(point) {
      const { area } = session;
      const isLarge = isDragging && area.width >= SMALLEST_SIDE && area.height >= SMALLEST_SIDE;
      session.area = isLarge ? area : { ...(desktop.elementAt(point) ?? SCREEN) };
      session.hovered = null;
      enterPhase("editing");
    },
  };
};

const movingArea = (from, area) => ({
  move(point) {
    const step = stepBetween(from, point);
    const x = clamp(area.x + step.x, 0, SCREEN.width - area.width);
    const y = clamp(area.y + step.y, 0, SCREEN.height - area.height);
    session.area = { ...area, x, y };
    render();
  },
  release: render,
});

const resizingArea = (grip, area) => ({
  move(point) {
    session.area = pulledBy(grip, area, point);

    if (grip.across !== 0.5) {
      keepRatio();
    }

    refreshArea();
  },
  release: render,
});

const movingDrawings = (from) => {
  let last = from;
  let hasMoved = false;

  return {
    move(point) {
      if (!hasMoved) {
        remember();
        hasMoved = true;
      }

      movePicked(stepBetween(last, point));
      last = point;
      render();
    },
    release: refreshTools,
  };
};

const boxingDrawings = (from) => ({
  move(point) {
    session.box = areaBetween(from, point);
    render();
  },
  release(point) {
    const box = areaBetween(from, point);
    session.box = null;
    session.picked = [...session.drawings.keys()].filter((index) => touches(boundsOf(session.drawings[index]), box));
    refreshTools();
  },
});

const drawing = (from) => {
  session.live = startDrawing(session.tool, session.styles[session.tool], from);

  return {
    move(point, isRegular) {
      session.live = session.live && followPointer(session.live, from, point, isRegular);
      render();
    },
    release() {
      const { live } = session;
      session.live = null;

      if (live && isWorthKeeping(live)) {
        addDrawings(withPicture(live));
      }

      refreshTools();
    },
  };
};

const PRESSES = {
  select: pressWithSelect,
  text: startTyping,
  badge: placeBadge,
  pixelate: pressWithPixelate,
};

function pulledBy({ across, down }, area, point) {
  const right = area.x + area.width;
  const bottom = area.y + area.height;
  const sides = {
    left: across === 0 ? Math.min(point.x, right - SMALLEST_SIDE) : area.x,
    right: across === 1 ? Math.max(point.x, area.x + SMALLEST_SIDE) : right,
    top: down === 0 ? Math.min(point.y, bottom - SMALLEST_SIDE) : area.y,
    bottom: down === 1 ? Math.max(point.y, area.y + SMALLEST_SIDE) : bottom,
  };

  return { x: sides.left, y: sides.top, width: sides.right - sides.left, height: sides.bottom - sides.top };
}

function pressWithSelect(point, event) {
  const index = topmostAt(session.drawings, point);
  const isOverDrawing = index >= 0;
  const isPicked = session.picked.includes(index);

  if (isOverDrawing && event.shiftKey) {
    session.picked = isPicked ? session.picked.filter((other) => other !== index) : [...session.picked, index];
    refreshTools();
    return null;
  }

  if (!isPicked) {
    session.picked = isOverDrawing ? [index] : [];
    refreshTools();
  }

  return isOverDrawing ? movingDrawings(point) : boxingDrawings(point);
}

function placeBadge(point) {
  addDrawings({ kind: "badge", ...session.styles.badge, at: point });
  refreshTools();
}

function pressWithPixelate(point) {
  const detail = visibleDetails().find(({ area }) => contains(area, point));

  if (!detail) {
    return drawing(point);
  }

  hideDetails([detail]);
  refreshTools();

  return null;
}

function pressWhileEditing(point, event) {
  const { area, tool, drawings, isLocked } = session;
  const grip = gripAt(point);
  const isInside = contains(area, point);
  const isOnEdge = !contains(area, point, -GRIP_INSET / currentScale());

  if (grip && (tool === null || isOnEdge)) {
    return resizingArea(grip, area);
  }

  if (tool === "select" || (tool !== null && contains(area, point, isLocked ? LOCKED_REACH : 0))) {
    return (PRESSES[tool] ?? drawing)(point, event);
  }

  if (isLocked) {
    return null;
  }

  if (tool === null && isInside) {
    return movingArea(point, area);
  }

  if (drawings.length > 0) {
    return null;
  }

  pickAgain();

  return pickingArea(point);
}

function pressRightButton() {
  if (session.phase !== "editing") {
    cancelCapture();
    return;
  }

  if (hasPicked() || session.tool !== null) {
    stepOut();
    return;
  }

  if (!session.isLocked) {
    pickAgain();
  }
}

const PHASE_PRESSES = {
  idle: startCapture,
  picking: pickingArea,
  editing: pressWhileEditing,
};

function cursorAt(point) {
  const { area, tool, isLocked } = session;
  const grip = gripAt(point);

  if (grip) {
    return `${grip.cursor}-resize`;
  }

  return tool === null && !isLocked && contains(area, point) ? "move" : "";
}

const PHASE_HOVERS = {
  idle: () => {},
  picking(point) {
    session.hovered = desktop.elementAt(point);
    render();
  },
  editing(point) {
    screen.style.cursor = cursorAt(point);
  },
};

screen.addEventListener("pointerdown", (event) => {
  if (session.isSizePanelOpen) {
    closeSizePanel();
  }

  if (event.button === RIGHT_BUTTON && session.phase !== "idle") {
    pressRightButton();
    return;
  }

  session.gesture = PHASE_PRESSES[session.phase](pointOf(event), event) ?? null;

  if (session.gesture) {
    screen.setPointerCapture(event.pointerId);
  }
});

screen.addEventListener("pointermove", (event) => {
  const point = pointOf(event);

  if (session.gesture) {
    session.gesture.move(point, event.shiftKey);
    return;
  }

  PHASE_HOVERS[session.phase](point);
});

screen.addEventListener("pointerup", (event) => {
  const { gesture } = session;
  session.gesture = null;
  gesture?.release(pointOf(event));
});

screen.addEventListener("pointerleave", () => {
  if (session.phase === "picking" && !session.gesture) {
    session.hovered = null;
    render();
  }
});
