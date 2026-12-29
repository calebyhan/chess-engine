// Uses the built page like a person, in Chromium. It knows the present design, so change
// it together with the page: npm run build && npm run test:page [-- folder for screenshots]
import assert from "node:assert/strict";
import { chromium, devices } from "playwright";
import { preview } from "vite";

const shots = process.argv[2];
const server = await preview({ preview: { port: 0, host: "127.0.0.1" } });
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });

async function open(options = {}) {
  const context = await browser.newContext(options);
  const page = await context.newPage();
  page.problems = [];
  page.on("pageerror", (e) => page.problems.push(e.message));
  page.on("console", (m) => m.type() === "error" && page.problems.push(m.text()));
  const started = Date.now();
  await page.goto(url);
  await status(page, "Your move");
  console.log(`  ready after ${Date.now() - started} ms`);
  return page;
}
const status = (page, text) =>
  page.waitForFunction((t) => document.getElementById("status").textContent.includes(t), text, { timeout: 20_000 });
const moves = (page) => page.locator("#moves button").allTextContents();
const square = (page, name) => page.locator(`#board .square[data-square="${name}"]`);
const shoot = (page, name) => shots && page.screenshot({ path: `${shots}/${name}.png`, fullPage: true });
async function type(page, ...list) {
  for (const move of list) {
    await page.fill("#typed", move);
    await page.press("#typed", "Enter");
  }
}
const load = async (page, text) => {
  if (!(await page.locator("#import-panel").evaluate((panel) => panel.open))) {
    await page.locator("#import-panel summary").click();
  }
  await page.fill("#text", text);
  await page.click("#import button[type=submit]");
};
async function tapMove(page, from, to) {
  for (const name of [from, to]) {
    const box = await square(page, name).boundingBox();
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  }
}

const checks = {
  async "the appearance of the system, until one is chosen"() {
    const page = await open({ colorScheme: "light" });
    const theme = () => page.locator("html").getAttribute("data-theme");
    assert.equal(await theme(), "light");
    assert.equal(await page.locator("#theme").inputValue(), "system");
    await page.emulateMedia({ colorScheme: "dark" });
    await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
    await page.click("#settings");
    await page.selectOption("#theme", "light");
    await page.reload();
    assert.equal(await theme(), "light");
    return page;
  },
  async "a game against the engine"() {
    const page = await open({ viewport: { width: 1280, height: 800 } });
    await page.click("#settings");
    await page.selectOption("#theme", "light");
    assert.equal(await page.locator("html").getAttribute("data-theme"), "light");
    await page.selectOption("#theme", "dark");
    await page.locator("#settings-dialog button.primary").click();
    await page.click("#flip");
    await page.waitForFunction(() => document.getElementById("file-labels").firstElementChild.textContent === "h");
    assert.equal(await page.locator("#top-player .player-name").textContent(), "You");
    await page.click("#flip");
    await page.waitForFunction(() => document.getElementById("file-labels").firstElementChild.textContent === "a");
    await tapMove(page, "e2", "e4");
    await page.waitForFunction(() => document.querySelectorAll("#moves button").length === 2);
    await status(page, "Your move");
    // By dragging.
    const [a, b] = [await square(page, "d2").boundingBox(), await square(page, "d3").boundingBox()];
    await page.mouse.move(a.x + 20, a.y + 20);
    await page.mouse.down();
    await page.mouse.move(b.x + 20, b.y + 20, { steps: 5 });
    await page.mouse.up();
    await page.waitForFunction(() => document.querySelectorAll("#moves button").length === 4);
    await shoot(page, "play");
    await page.click("#take-back");
    assert.equal((await moves(page)).length, 2);
    await page.click("#previous");
    await status(page, "Looking back");
    await page.click("#last");
    await page.click("#resign");
    await status(page, "Black wins");
    await page.click("#new");
    await page.click("#new-side label:has([value=b])");
    await page.getByLabel("Full strength").check({ force: true });
    await page.click("#start-game");
    await status(page, "Your move");
    assert.equal((await moves(page)).length, 1);
    // Taking back while the engine thinks.
    await type(page, "e5");
    await page.click("#take-back");
    await page.waitForTimeout(2600);
    assert.equal((await moves(page)).length, 1);
    return page;
  },
  async "special moves and analysis"() {
    const page = await open({ viewport: { width: 1280, height: 800 } });
    await page.click("#analyse-tab");
    await page.waitForFunction(() => /Depth 1\d/.test(document.getElementById("depth").textContent));
    await load(page, "4k3/P7/8/8/8/8/8/4K2R w K - 0 1");
    await tapMove(page, "a7", "a8");
    await page.locator('.promotion-dialog-button-group[data-piece="wn"]').click();
    assert.deepEqual(await moves(page), ["a8=N"]);
    await page.click("#previous");
    await tapMove(page, "e1", "g1");
    await page.waitForFunction(() => document.querySelector("#moves button")?.textContent === "O-O");
    await load(page, "4k3/8/8/8/4pP2/8/8/4K3 b - f3 0 1");
    await tapMove(page, "e4", "f3");
    await page.waitForFunction(() => document.querySelector("#moves button")?.textContent === "exf3");
    await load(page, "nonsense");
    assert.match(await page.textContent("#import-error"), /not a FEN|No moves/);
    await load(page, "1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7#");
    assert.equal(await page.textContent("#import-error"), "");
    const slow = [];
    for (let i = 0; i < 7; i++) {
      const started = Date.now();
      await page.keyboard.press("ArrowRight");
      if (i < 6) await page.waitForFunction(() => document.getElementById("line").textContent);
      slow.push(Date.now() - started);
    }
    console.log(`  first line after a step, in ms: ${slow.slice(0, 6).join(" ")}`);
    await status(page, "Checkmate. White wins.");
    await page.click("#previous");
    // White has just been allowed a mate in one.
    await page.waitForFunction(() => document.getElementById("score").textContent === "#1");
    await page.click("#previous");
    await page.waitForTimeout(1500);
    await shoot(page, "analyse");
    await page.click("#toggle");
    assert.equal(await page.textContent("#depth"), "");
    // From analysis straight into a game.
    await page.click("#play-tab");
    await status(page, "Your move");
    return page;
  },
  async "phone"() {
    const page = await open({ ...devices["Pixel 7"], colorScheme: "dark" });
    for (const name of ["e2", "e4"]) await square(page, name).tap({ force: true });
    await page.waitForFunction(() => document.querySelectorAll("#moves button").length === 2);
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    assert.ok(wide <= 0, `${wide} pixels too wide`);
    await shoot(page, "phone-play");
    await page.click("#analyse-tab");
    await page.waitForFunction(() => /Depth 1\d/.test(document.getElementById("depth").textContent));
    await shoot(page, "phone-analyse");
    return page;
  },
};

let failed = 0;
for (const [name, check] of Object.entries(checks)) {
  try {
    const page = await check();
    assert.deepEqual(page.problems, []);
    console.log(`ok      ${name}`);
  } catch (e) {
    failed++;
    console.log(`FAILED  ${name}\n${e.stack}`);
  }
}
await browser.close();
await server.close();
process.exit(failed ? 1 : 0);
