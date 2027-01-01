// Checks data.js and the pages: every match, rating and commit must agree with CHANGELOG.md, and no
// link between the files may be broken. Run it with `node site/check.mjs`.
import { readFileSync, existsSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { experiments, opponents, ratings } from "./data.js";

const here = new URL(".", import.meta.url);
const log = readFileSync(new URL("../CHANGELOG.md", here), "utf8").replaceAll(",", "");
const problems = [];

const signed = (n) => (n > 0 ? "+" : "") + n;
for (const e of experiments) {
  if (e.commit) {
    try { execFileSync("git", ["cat-file", "-e", `${e.commit}^{commit}`], { cwd: here, stdio: "ignore" }); }
    catch { problems.push(`${e.name}: no commit ${e.commit}`); }
    if (!log.includes(e.commit)) problems.push(`${e.name}: ${e.commit} is not in the changelog`);
  }
  if (e.games === null) continue;
  // The line with this match has its number of games, its score and its result.
  const score = `${e.wins} / ${e.losses} / ${e.draws}`;
  const line = log.split(/\n(?=\||- |\n)|\n\n/).find((l) => l.replace(/\s+/g, " ").includes(score));
  if (!line) { problems.push(`${e.name}: no match ${score}`); continue; }
  const text = line.replace(/\s+/g, " ").replaceAll("**", "");
  if (!text.includes(String(e.games))) problems.push(`${e.name}: not ${e.games} games`);
  const result = new RegExp(`${signed(e.elo).replace("+", "\\+")}(\\.0)? ± ${e.error}(\\.0)?(?!\\d|\\.\\d)`);
  if (!result.test(text)) problems.push(`${e.name}: not ${signed(e.elo)} ± ${e.error}`);
}
for (const [name, rating, w, d, l, implied, before] of opponents) {
  if (!log.includes(`| ${name} | ${rating} | ${w} / ${l} / ${d} |`)) problems.push(`${name}: match differs`);
  if (w + d + l !== 400) problems.push(`${name}: not 400 games`);
  if (!new RegExp(`${name}.*\\| ${implied} \\| ${before} \\|`).test(log)) problems.push(`${name}: not ${implied} and ${before}`);
}
for (const r of ratings) if (!log.includes(`about ${r.rating}`)) problems.push(`Rating ${r.rating} is not in the changelog`);

for (const page of ["index.html", "experiments.html"]) {
  const html = readFileSync(new URL(page, here), "utf8");
  for (const [, w, d, l] of html.matchAll(/data-match="(\d+) (\d+) (\d+)"/g))
    if (!log.includes(`${w} / ${l} / ${d}`)) problems.push(`${page}: no match ${w} / ${l} / ${d}`);
  for (const [, link] of html.matchAll(/(?:href|src)="([^"#:]+)(?:#[^"]*)?"/g))
    if (!existsSync(new URL(link, here))) problems.push(`${page}: no file ${link}`);
}

if (problems.length) { console.error(problems.join("\n")); process.exit(1); }
console.log(`${experiments.length} changes, ${opponents.length} opponents and ${ratings.length} ratings agree with the changelog.`);
