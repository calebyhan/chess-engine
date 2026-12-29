# Web app

Play the engine or analyse with it in a browser. The engine is compiled to WebAssembly and runs on the
visitor's own computer, so the site is only files and needs no server.

## Run it

You need [Node](https://nodejs.org) 22 or later, Rust, and its WebAssembly target:

    rustup target add wasm32-wasip1
    cd web
    npm ci
    npm run dev

`npm run build` writes the finished site to `dist`. It works at any address, also in a subfolder.

## Test it

    npm test                      game rules, and the engine's node count
    npx playwright install chromium
    npm run test:browser          the built site in Chromium
    node tests/levels.mjs         levels against each other

In the browser's console, `await bench()` gives the node count and speed. The count must be 693959, as in the
normal build.

## Publish it

The site is at <https://chess-engine.calebhantech.workers.dev>, on Cloudflare, where files like these are free
to serve. To update it, build it and upload the contents of `dist` to the Worker `chess-engine` in Cloudflare's
dashboard.

## How it works

| File | Contents |
|---|---|
| `engine` | The engine's library with a few functions for the page to call |
| `src/wasm.js` | Starts the compiled engine and gives it a clock |
| `src/worker.js`, `src/engine.js` | Run it beside the page. Stopping a search ends the worker and starts a new one |
| `src/levels.js` | The playing levels |
| `src/game.js` | The moves of a game, FEN and PGN |
| `src/main.js` | The page |

The engine uses one thread and 32 MB for positions already searched. It needs WebAssembly SIMD: Chrome 91,
Firefox 89, Safari 16.4 or later.

## Licenses

The pieces are from Wikimedia Commons by Cburnett and Rfc1394, under
[CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). The page has to keep naming them.
