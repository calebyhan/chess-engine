# Web app

Play the engine or analyse with it in a browser: <https://chess-engine.calebhantech.workers.dev>. The engine is
compiled to WebAssembly and runs on the visitor's own computer, so the site is only files and needs no server.

## Run it

You need [Node](https://nodejs.org) 22.19 or later, Rust, and its WebAssembly target:

    rustup target add wasm32-wasip1
    cd web
    npm ci
    npm run dev

`npm run dev` shows changes to the page as you save them. `npm run build` writes the finished site to `dist`.

## Change the design

The page and what it does are apart, so a new design can replace all of `index.html` and `src/page`:

| Folder | Contents |
|---|---|
| `src/core` | The engine, the rules and the game. It knows nothing about the page |
| `src/page`, `index.html` | The present design, in plain HTML, CSS and JavaScript |
| `engine` | The Rust code that makes the engine's library callable from a page |

A page needs only this:

```js
import { Engine, LEVELS, Session, lineText } from "./src/core/index.js";

const session = new Session(new Engine());
session.subscribe((state) => draw(state)); // after every change
draw(session.state); // the state right now
session.start(); // loads the engine
```

[src/core/session.js](src/core/session.js) describes every field of the state at its top, such as `fen`, `moves`,
`canMove`, `thinking`, `result` and `analysis`. These are the things a person can do:

| Call | What it does |
|---|---|
| `move("e2e4")` | Plays a move, also as `"Nf3"`. Returns whether it was possible |
| `movesFrom("e2")` | Where a piece can go |
| `newGame({ player, level })` | `player` is `"w"`, `"b"` or `"random"`, `level` an index into `LEVELS` |
| `takeBack()`, `resign()`, `setLevel(level)` | During a game |
| `goTo(ply)` | Looks at the position after so many moves |
| `setMode("play")`, `setMode("analyse")` | Goes from one to the other with the same game |
| `setAnalysing(true)` | Switches analysis on or off |
| `load(text)`, `clear()`, `pgn()` | FEN and PGN. `load` throws an error whose text can be shown |

It works with any framework. In React, for example, `useSyncExternalStore(session.subscribe, () => session.state)`
gives the state. Vite, which builds the site, has plugins for the usual ones. The board is
[cm-chessboard](https://github.com/shaack/cm-chessboard) and can be replaced too.

Keep the credit for the pieces on the page for as long as you use them.

## Test it

    npm test                      the core and the engine's node count, without a browser
    npm run test:browsers         the core in Chromium, Firefox and WebKit, and that the built page loads
    npm run test:page             the present design, used like a person would
    node tests/levels.mjs         levels against each other

The two with browsers need `npx playwright install` once, or only `npx playwright install chromium` and
`npm run test:browsers -- chromium`. Build the site before them. `tests/page.mjs` knows the present design, so
change it with the page. The others stay as they are.

## Publish it

[The workflow](../.github/workflows/web.yml) runs on every push that touches the web app or the engine. If all
tests pass, it publishes:

- `main` becomes the live site.
- Every other branch gets a preview at its own public address, which is in the summary of the run.

It needs two secrets, under Settings, Secrets and variables, Actions on GitHub. Without them it only tests.

| Secret | Value |
|---|---|
| `CLOUDFLARE_API_TOKEN` | A token from Cloudflare's **Account API tokens** page that can edit Workers |
| `CLOUDFLARE_ACCOUNT_ID` | The account's ID, from the address of Cloudflare's dashboard |

## Good to know

- A search cannot be interrupted from outside. Stopping one ends its worker and starts a new one.
- The engine here is the version at `de4e157`, which `engine/Cargo.toml` names. Newer ones have a network of 46 MB, too much
  to download and more than Cloudflare allows in one file. They can run in a browser too, with the same results.
- The engine uses one thread and 32 MB for positions already searched. More threads would need two response
  headers, `Cross-Origin-Opener-Policy` and `Cross-Origin-Embedder-Policy`, in `public/_headers`, and changes to
  the engine's build.
- It needs WebAssembly SIMD: Chrome 91, Firefox 89, Safari 16.4 or later.

## Licenses

The pieces are from Wikimedia Commons by Cburnett and Rfc1394, under
[CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). The page has to keep naming them.
