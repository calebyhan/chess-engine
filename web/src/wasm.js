// Starts the compiled engine and hides its memory. Used by the worker and the tests.

/** Calls `onLine` with every line the engine sends. */
export async function startEngine(module, onLine) {
  let memory;
  const bytes = (at, length) => new Uint8Array(memory.buffer, at, length);
  const text = (at, length) => new TextDecoder().decode(bytes(at, length));

  // The few system calls that the engine makes: a clock, and a console for panics.
  const system = {
    environ_sizes_get(count, size) {
      const view = new DataView(memory.buffer);
      view.setUint32(count, 0, true);
      view.setUint32(size, 0, true);
      return 0;
    },
    environ_get: () => 0,
    clock_time_get(_id, _precision, to) {
      const nanoseconds = BigInt(Math.round(performance.now() * 1e6));
      new DataView(memory.buffer).setBigUint64(to, nanoseconds, true);
      return 0;
    },
    fd_write(_file, parts, count, written) {
      const view = new DataView(memory.buffer);
      let total = 0;
      for (let i = 0; i < count; i++) {
        const at = view.getUint32(parts + 8 * i, true);
        const length = view.getUint32(parts + 8 * i + 4, true);
        console.error(text(at, length));
        total += length;
      }
      view.setUint32(written, total, true);
      return 0;
    },
    proc_exit(code) {
      throw new Error(`the engine ended with code ${code}`);
    },
  };

  const { exports } = await WebAssembly.instantiate(module, {
    page: { send: (at, length) => onLine(text(at, length)) },
    wasi_snapshot_preview1: system,
  });
  memory = exports.memory;
  exports._initialize();

  return {
    setPosition(fen, moves) {
      const input = new TextEncoder().encode(`${fen}\n${moves.join(" ")}`);
      bytes(exports.input(input.length), input.length).set(input);
      return exports.set_position() !== 0;
    },
    newGame: () => exports.new_game(),
    go: (milliseconds) => exports.go(milliseconds),
    goWeak: ({ nodes, spread, most }) =>
      exports.go_weak(nodes, spread, most, Math.floor(Math.random() * 2 ** 32)),
    bench: () => exports.run_bench(),
  };
}
