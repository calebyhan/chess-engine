import { experiments, stages } from "./data.js";
import { bar, count, element } from "./draw.js";

const form = document.querySelector(".filters"), body = document.querySelector("#log tbody");
const words = {
  kept: "Kept", fix: "Kept as a fix", rejected: "Rejected", undecided: "Undecided", failed: "Failed another test", replaced: "Replaced by a better one",
};

function row(e) {
  const score = element("td", { class: "score" });
  if (e.games === null) score.append(element("small", {}, "Plays the same moves, faster"));
  else score.append(bar(e.wins, e.draws, e.losses), element("small", {}, `${count(e.games)} games`));
  // The later matches are given to a tenth.
  const digits = e.stage < 8 ? 0 : 1;
  const elo = element("td", { class: "elo" });
  if (e.games !== null) elo.append(`${e.elo > 0 ? "+" : e.elo < 0 ? "−" : ""}${Math.abs(e.elo).toFixed(digits)} `, element("span", {}, `± ${e.error.toFixed(digits)}`));
  const outcome = element("td", { class: "outcome" });
  outcome.append(e.commit ? element("a", { href: `https://github.com/calebyhan/chess-engine/commit/${e.commit}` }, words[e.outcome]) : words[e.outcome]);
  return element("tr", { class: e.kept ? "kept" : "" }, element("td", { class: "change" }, e.name), score, elo, outcome);
}

function draw() {
  const { type, outcome, order } = Object.fromEntries(new FormData(form));
  const shown = experiments.filter((e) =>
    (!type || e.type === type) && (!outcome || e.kept === (outcome === "kept")));
  const rows = [];
  if (order === "time")
    for (const [stage, name] of Object.entries(stages)) {
      const some = shown.filter((e) => e.stage === Number(stage));
      if (some.length) rows.push(element("tr", { class: "stage" }, element("td", { colspan: 4 }, name)), ...some.map(row));
    }
  else {
    const sign = order === "best" ? -1 : 1;
    rows.push(...shown.filter((e) => e.games !== null).sort((a, b) => sign * (a.elo - b.elo)).map(row));
  }
  body.replaceChildren(...rows);
  const listed = body.querySelectorAll("tr:not(.stage)").length;
  form.querySelector("output").textContent = `${listed} of ${experiments.length} changes`;
}
form.addEventListener("change", draw);
form.addEventListener("submit", (e) => e.preventDefault());
draw();
