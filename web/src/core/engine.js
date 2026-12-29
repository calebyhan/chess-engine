// The page's side of the engine: loads it once and runs one search at a time.
import engineUrl from "./engine.wasm?url";
import { parseLine } from "./uci.js";

// A module with a single SIMD instruction. Browsers without SIMD reject it.
const SIMD_TEST = new Uint8Array([
  0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15,
  253, 98, 11,
]);

async function download(onProgress) {
  const response = await fetch(engineUrl);
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  const reader = response.body.getReader();
  const chunks = [];
  let received = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    received += value.length;
    onProgress(received);
  }
  return WebAssembly.compile(await new Blob(chunks).arrayBuffer());
}

export class Engine {
  #module;
  #worker;
  /** The running search, if any. */
  #search;

  /** Whether this browser can run the engine. */
  isSupported() {
    return typeof WebAssembly === "object" && WebAssembly.validate(SIMD_TEST);
  }

  /** `onProgress` is told how many bytes have arrived. */
  async load(onProgress) {
    this.#module = await download(onProgress);
    this.#start();
  }

  #start() {
    const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
    worker.onmessage = ({ data }) => this.#receive(data);
    worker.onerror = (event) => {
      event.preventDefault();
      const search = this.#search;
      this.#restart();
      search?.reject(new Error(event.message || "the engine stopped"));
    };
    worker.postMessage({ module: this.#module });
    this.#worker = worker;
  }

  #restart() {
    this.#search = undefined;
    this.#worker.terminate();
    this.#start();
  }

  #receive(line) {
    const search = this.#search;
    if (!search) return;
    const answer = parseLine(line);
    if (answer.type === "info") return search.onInfo?.(answer);
    this.#search = undefined;
    if (answer.type === "error") search.reject(new Error(answer.text));
    else search.resolve(answer);
  }

  /** Ends the running search. Its promise is then never settled. */
  stop() {
    if (this.#search) this.#restart();
  }

  /** Searches the position after `moves` from `fen`, in place of any running search. */
  search({ fen, moves, level, onInfo }) {
    this.stop();
    return new Promise((resolve, reject) => {
      this.#search = { resolve, reject, onInfo };
      this.#worker.postMessage({ fen, moves, level });
    });
  }

  /** The engine's own check: a fixed count of positions, and the speed. */
  bench() {
    this.stop();
    return new Promise((resolve, reject) => {
      this.#search = { resolve, reject };
      this.#worker.postMessage({ bench: true });
    });
  }
}
