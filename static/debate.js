// Everything on the page is readable without this file.

const peek = document.querySelector("#peek");
const resting = peek.textContent;
for (const dot of document.querySelectorAll(".dots a.dot")) {
  const show = () => {
    const name = document.createElement("b");
    name.textContent = dot.getAttribute("aria-label");
    peek.replaceChildren(name, `“${dot.dataset.quote}”`);
  };
  const rest = () => (peek.textContent = resting);
  dot.addEventListener("mouseenter", show);
  dot.addEventListener("focus", show);
  dot.addEventListener("mouseleave", rest);
  dot.addEventListener("blur", rest);
}

const walk = document.querySelector("#walkthrough");
if (walk) {
  const steps = [...walk.querySelectorAll(".step")];
  const buttons = [...walk.querySelectorAll("[data-step]")];
  const moves = [...walk.querySelectorAll("[data-move]")];
  let current = 0;
  const go = (index) => {
    current = Math.min(Math.max(index, 0), steps.length - 1);
    steps.forEach((step, i) => step.classList.toggle("now", i === current));
    buttons.forEach((button, i) =>
      i === current ? button.setAttribute("aria-current", "step") : button.removeAttribute("aria-current"),
    );
    moves[0].disabled = current === 0;
    moves[1].disabled = current === steps.length - 1;
  };
  buttons.forEach((button, i) => button.addEventListener("click", () => go(i)));
  moves.forEach((button) => button.addEventListener("click", () => go(current + Number(button.dataset.move))));
  walk.classList.add("js");
  walk.querySelectorAll(".stepper, .step-nav").forEach((part) => (part.hidden = false));
  go(0);
}
