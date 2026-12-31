// Runs src/core in real browsers, whatever the page looks like, and opens the built page.
// npm run build && npm run test:browsers [-- chromium firefox webkit]
import assert from "node:assert/strict";
import * as playwright from "playwright";
import { createServer, preview } from "vite";

const names = process.argv.length > 2 ? process.argv.slice(2) : ["chromium", "firefox", "webkit"];
const listen = { port: 0, host: "127.0.0.1" };
const source = await createServer({ server: listen, logLevel: "error" });
await source.listen();
const built = await preview({ preview: listen });

/** Runs in the browser. */
async function useCore() {
  const { Engine, Session } = window.core;
  const session = new Session(new Engine());
  const until = (done) =>
    new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(JSON.stringify(session.state))), 30_000);
      const look = () => {
        if (!done(session.state)) return;
        clearTimeout(timer);
        stop();
        resolve();
      };
      const stop = session.subscribe(look);
      look();
    });
  session.start();
  await until((s) => s.engine !== "loading");
  if (session.state.engine !== "ready") return { state: session.state };
  session.move("e4");
  await until((s) => s.moves.length === 2);
  session.load("1. f3 e5 2. g4");
  // Changing the position stops one search after another.
  for (const ply of [1, 2, 3]) session.goTo(ply);
  await until((s) => s.analysis?.depth >= 8);
  const { scoreText, line } = session.state.analysis;
  session.setAnalysing(false);

  const engine = new Engine();
  await engine.load(() => {});
  const { nodes, speed } = await engine.bench();
  return { state: session.state, scoreText, best: line[0].san, nodes, speed };
}

let failed = 0;
for (const name of names) {
  const browser = await playwright[name].launch();
  try {
    const page = await browser.newPage();
    const problems = [];
    page.on("pageerror", (e) => problems.push(e.message));
    await page.goto(`${source.resolvedUrls.local[0]}tests/browsers.html`);
    await page.waitForFunction(() => window.core);
    const result = await page.evaluate(useCore);
    assert.equal(result.state.engine, "ready");
    assert.equal(result.scoreText, "−#1");
    assert.equal(result.best, "Qh4#");
    assert.equal(result.nodes, 489185, "the engine must search as in the normal build");

    const engine = page.waitForResponse((r) => r.url().endsWith(".wasm"), { timeout: 20_000 });
    await page.goto(built.resolvedUrls.local[0]);
    assert.ok((await engine).ok(), "the built page loads the engine");
    await page.waitForTimeout(1000);
    assert.deepEqual(problems, []);
    console.log(`ok      ${name} ${browser.version()}, ${result.speed} positions a second`);
  } catch (e) {
    failed++;
    console.log(`FAILED  ${name}\n${e.stack}`);
  }
  await browser.close();
}
await source.close();
await built.close();
process.exit(failed ? 1 : 0);
