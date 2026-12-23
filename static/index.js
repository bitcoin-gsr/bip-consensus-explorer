const search = document.querySelector("#search");
const layer = document.querySelector("#layer");
const status = document.querySelector("#status");
const rows = [...document.querySelectorAll(".bip-row")];
const count = document.querySelector("#result-count");
const empty = document.querySelector("#empty-state");

function filterRows() {
  const query = search.value.trim().toLowerCase();
  let visible = 0;

  for (const row of rows) {
    const matches =
      row.dataset.search.includes(query) &&
      row.dataset.layer.includes(layer.value) &&
      row.dataset.status.includes(status.value);
    row.hidden = !matches;
    visible += Number(matches);
  }

  count.textContent = `${visible} ${visible === 1 ? "result" : "results"}`;
  empty.hidden = visible !== 0;
}

search.addEventListener("input", filterRows);
layer.addEventListener("change", filterRows);
status.addEventListener("change", filterRows);
