import { data, experiments, game, lichess, opponents, ratings } from "./data.js";
import { bar, board, count, element } from "./draw.js";

const $ = (selector) => document.querySelector(selector);

// Rating chart
const chart = $("#rating svg"), note = $("#rating-note");
const day = 86400000, start = Date.parse("2026-12-21T20:14-05:00"), end = Date.parse("2027-01-01T00:00-05:00");
const when = (time) => new Date(time).toLocaleDateString("en-US", { month: "long", day: "numeric", timeZone: "America/New_York" });

function show(r, group) {
  chart.querySelector(".on")?.classList.remove("on");
  group.classList.add("on");
  note.replaceChildren(element("b", {}, `${r.label}, ${when(r.time)}: about ${r.rating}, give or take ${r.error}.`), ` ${r.note}`);
}

function drawRatings() {
  const width = chart.clientWidth, height = chart.clientHeight, narrow = width < 640;
  const left = 38, right = narrow ? 14 : 80, top = 16, bottom = 28;
  const x = (time) => left + (time - start) / (end - start) * (width - left - right);
  const y = (rating) => top + (3800 - rating) / 1500 * (height - top - bottom);
  const parts = [];
  for (const r of [2400, 2800, 3200, 3600])
    parts.push(element("line", { class: "grid", x1: left, x2: width - right, y1: y(r), y2: y(r) }), element("text", { x: 0, y: y(r) + 4 }, String(r)));
  for (let d = Date.parse("2026-12-22T00:00-05:00"), i = 22; i <= 31; i++, d += day)
    if (!narrow || i % 2 === 0) parts.push(element("text", { x: x(d + day / 2), y: height - 4, "text-anchor": "middle" }, `Dec ${i}`));
  const points = ratings.map((r) => [x(Date.parse(r.time)), y(r.rating)]);
  parts.push(element("path", { class: "line", d: "M" + points.map((p) => p.join(" ")).join("L") }));
  // Where each label goes: aside, down, anchor. The others would run into each other.
  const labels = { 0: [12, 5, "start"], 1: [12, 5, "start"], 2: [-12, -6, "end"], 7: [0, 30, "middle"], 8: [narrow ? 8 : 0, -20, narrow ? "end" : "middle"] };
  ratings.forEach((r, i) => {
    const [px, py] = points[i];
    const group = element("g", { tabindex: 0, role: "img", "aria-label": `${r.label}, ${when(r.time)}: about ${r.rating}, give or take ${r.error}` },
      element("line", { class: "error", x1: px, x2: px, y1: y(r.rating + r.error), y2: y(r.rating - r.error) }),
      element("circle", { class: "dot", cx: px, cy: py, r: 6 }),
      element("circle", { class: "hit", cx: px, cy: py, r: 18 }));
    if (labels[i]) {
      const [dx, dy, anchor] = labels[i], text = element("text", { class: "value", x: px + dx, y: py + dy, "text-anchor": anchor }, String(r.rating));
      if (!narrow || i === 0 || i === 1) text.append(` ${r.label.toLowerCase()}`);
      group.append(text);
    }
    for (const event of ["pointerenter", "focus", "click"]) group.addEventListener(event, () => show(r, group));
    parts.push(group);
  });
  chart.replaceChildren(...parts);
  show(ratings.at(-1), chart.lastElementChild);
}
new ResizeObserver(drawRatings).observe(chart);
for (const r of ratings)
  $("#rating-rows").append(element("tr", {}, element("td", {}, when(r.time)), element("td", {}, r.label), element("td", {}, `${r.rating} ± ${r.error}`), element("td", {}, r.note)));

// Matches written in the page as data-match="wins draws losses"
for (const match of document.querySelectorAll("[data-match]")) {
  const [w, d, l] = match.dataset.match.split(" ").map(Number);
  match.querySelector("p").append(element("span", {}, `${count(w)} / ${count(d)} / ${count(l)}`));
  match.append(bar(w, d, l));
}

const line = (...cells) => element("div", {}, ...cells);
const cell = (text, name = "") => element("span", { class: name }, text);
for (const [name, rating, w, d, l, implied, before] of opponents)
  $("#opponents").append(line(cell(name), cell(String(rating)), bar(w, d, l), element("span", { class: "end" }, element("small", {}, "implies "), String(implied)), element("span", { class: "before" }, String(before))));
for (const [range, w, d, l] of lichess)
  $("#lichess").append(line(cell(range), bar(w, d, l), cell(`${w} / ${d} / ${l}`, "end")));
const most = Math.max(...data.map((d) => d[1]));
for (const [name, millions] of data) {
  const size = millions < 1000 ? `${millions} million` : `${(millions / 1000).toFixed(2)} billion`;
  $("#data").append(line(cell(name), element("span", { class: "amount" }, element("i", { style: `width: ${millions / most * 60}%` }), size)));
}

// One square for each change
const kept = experiments.filter((e) => e.kept);
$("#kept").textContent = kept.length;
$("#not-kept").textContent = experiments.length - kept.length;
for (const e of [...kept, ...experiments.filter((e) => !e.kept)])
  $("#squares").append(element("i", { class: e.kept ? "kept" : "", title: `${e.name}: ${e.kept ? "kept" : "not kept"}` }));

// Boards
for (const svg of document.querySelectorAll("svg[data-position]"))
  board(svg, svg.dataset.position, { black: "black" in svg.dataset, arrow: svg.dataset.arrow });

// The game that can be stepped through
const steps = $("#replay"), last = game.length;
let at = last;
function go(to) {
  at = Math.max(0, Math.min(last, to));
  const [san, squares, position] = at ? game[at - 1] : ["", "", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"];
  board(steps.querySelector(".board"), position, { move: squares });
  steps.querySelector("output").textContent = at ? `${Math.ceil(at / 2)}${at % 2 ? "." : "…"} ${san}` : "Start";
  for (const b of steps.querySelectorAll("button")) b.disabled = at === (b.dataset.to < 0 ? 0 : last);
}
for (const b of steps.querySelectorAll("button")) b.addEventListener("click", () => go(at + Number(b.dataset.to)));
steps.addEventListener("keydown", (e) => {
  const by = { ArrowLeft: -1, ArrowRight: 1, Home: -last, End: last }[e.key];
  if (by) { e.preventDefault(); go(at + by); }
});
go(last);
