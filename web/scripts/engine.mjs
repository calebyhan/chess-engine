// Compiles the engine to WebAssembly and puts it where the page looks for it.
import { execFileSync } from "node:child_process";
import { copyFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));

// These would replace the flags in engine/.cargo/config.toml.
const env = { ...process.env };
delete env.RUSTFLAGS;
delete env.CARGO_ENCODED_RUSTFLAGS;

try {
  execFileSync("cargo", ["build", "--release", "--target-dir", path("../engine/target")], {
    cwd: path("../engine"),
    env,
    stdio: "inherit",
  });
} catch {
  console.error("\nIf the target is missing, run: rustup target add wasm32-wasip1");
  process.exit(1);
}
const from = path("../engine/target/wasm32-wasip1/release/chess_engine_web.wasm");
const to = path("../src/core/engine.wasm");
copyFileSync(from, to);
console.log(`src/core/engine.wasm: ${(statSync(to).size / 1e6).toFixed(1)} MB`);
