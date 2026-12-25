import { icon } from "../icons.js";
import { translate } from "../language.js";
import { newCanvas } from "./canvas.js";
import { PICTURE_SCALE, desktop } from "./desktop.js";
import { paintDrawings } from "./drawings.js";
import { SCREEN } from "./geometry.js";
import { copiedCardHtml, pinHtml } from "./templates.js";
import { NOTICES } from "./texts.js";
import { stage } from "./view.js";

const NOTICE_TIME = 2200;
const FILE_NAME = "capta.png";

const card = document.querySelector("#copied-card");
const toast = document.querySelector("#toast");

let noticeEnd;

export function pictureOf(area, drawings) {
  const canvas = newCanvas(area.width * PICTURE_SCALE, area.height * PICTURE_SCALE);
  const context = canvas.getContext("2d");
  context.setTransform(PICTURE_SCALE, 0, 0, PICTURE_SCALE, -area.x * PICTURE_SCALE, -area.y * PICTURE_SCALE);
  context.drawImage(desktop.canvas, 0, 0, SCREEN.width, SCREEN.height);
  paintDrawings(context, drawings, area);

  return canvas;
}

export async function copyPicture(canvas) {
  const picture = new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
  await tryToCopy(() => navigator.clipboard.write([new ClipboardItem({ "image/png": picture })]));
}

export async function copyWords(words) {
  await tryToCopy(() => navigator.clipboard.writeText(words));
}

export function showNotice(name, count) {
  const isGood = name === "saved" || name === "textCopied";
  toast.innerHTML = `${isGood ? icon("check") : ""}<span>${translate(NOTICES[name]).replace("{}", count)}</span>`;
  toast.classList.add("show");
  clearTimeout(noticeEnd);
  noticeEnd = setTimeout(() => toast.classList.remove("show"), NOTICE_TIME);
}

export function showCard(copied) {
  card.innerHTML = copiedCardHtml(copied);
  card.classList.add("show");
}

export function hideCard() {
  card.classList.remove("show");
}

export function download(picture) {
  const link = document.createElement("a");
  link.href = picture;
  link.download = FILE_NAME;
  link.click();
  showNotice("saved");
}

export function pinPicture(picture, area) {
  const pin = document.createElement("div");
  pin.className = "pin";
  pin.innerHTML = pinHtml(picture);
  pin.style.left = shareOf(area.x, SCREEN.width);
  pin.style.top = shareOf(area.y, SCREEN.height);
  pin.style.width = shareOf(area.width, SCREEN.width);
  pin.style.height = shareOf(area.height, SCREEN.height);
  pin.querySelector("button").addEventListener("click", () => pin.remove());
  pin.addEventListener("pointerdown", (event) => dragPin(pin, event));
  stage.append(pin);
}

function dragPin(pin, press) {
  if (press.target.closest("button")) {
    return;
  }

  const grabbed = { x: press.clientX - pin.offsetLeft, y: press.clientY - pin.offsetTop };

  const follow = (event) => {
    pin.style.left = shareOf(event.clientX - grabbed.x, stage.clientWidth);
    pin.style.top = shareOf(event.clientY - grabbed.y, stage.clientHeight);
  };

  press.preventDefault();
  pin.setPointerCapture(press.pointerId);
  pin.addEventListener("pointermove", follow);
  pin.addEventListener("lostpointercapture", () => pin.removeEventListener("pointermove", follow), { once: true });
}

function shareOf(value, whole) {
  return `${(value / whole) * 100}%`;
}

async function tryToCopy(copy) {
  try {
    await copy();
  } catch {
    return;
  }
}

card.addEventListener("animationend", (event) => {
  if (event.target.matches(".arc")) {
    hideCard();
  }
});
