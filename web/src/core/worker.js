// Runs the engine apart from the page. A search cannot be interrupted from outside,
// so the page stops one by ending this worker and starting another.
import { startEngine } from "./wasm.js";

let engine;

onmessage = async ({ data }) => {
  if (data.module) {
    engine = startEngine(data.module, (line) => postMessage(line));
    return;
  }
  const e = await engine;
  if (data.bench) return e.bench();
  if (!e.setPosition(data.fen, data.moves)) return;
  if (data.level.nodes) e.goWeak(data.level);
  else e.go(data.level.milliseconds);
};

// Without this, a failure inside an async handler would not reach the page.
addEventListener("unhandledrejection", (event) => {
  throw event.reason;
});
