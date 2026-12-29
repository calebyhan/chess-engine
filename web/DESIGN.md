# Web app design

The web app is a board-first chess workbench. Play and Analysis share the same arrangement so a player can examine positions without losing their orientation. The steel blue board brings the colour, everything around it is neutral, and spacing does the work that boxes and lines would otherwise do.

## Visual system

| Role | Dark | Light |
| --- | --- | --- |
| Page | `#191a1a` | `#f7f7f5` |
| Dialogs | `#212222` | `#ffffff` |
| Primary text | `#ecebe8` | `#1d1e1e` |
| Secondary text | `#a9a8a4` | `#5b5c5a` |
| Rules | `#3b3c3b` | `#d3d3ce` |
| Focus | `#a9c4d9` | `#33607f` |
| Current move | `#33383c` | `#dde5eb` |
| Best move, as text | `#ec9163` | `#a8471a` |
| Best move, as arrow | `#d0672f` | `#d0672f` |
| Light square | `#dce7ef` | `#dce7ef` |
| Dark square | `#7895ab` | `#7895ab` |

The page follows the system's light or dark appearance by default. Settings can fix it to either one. All colors are defined as semantic CSS variables in `src/page/style.css`.

- Orange belongs to the engine's suggestion only: the arrow and the move it stands for. Nothing else uses it.
- Libre Franklin sets the interface at 15 px, and Source Serif 4 sets the moves, like a printed game score. Numbers are tabular.
- Icons appear only where they replace words: move navigation, settings, close and disclosure. Labelled controls are plain text.
- The header, board, moves and footer share the same left and right edges.

## Workspace and interactions

- The header contains mode navigation, new game, and settings.
- The board is the focal point, sized to its available width and height, with coordinates in its edge squares, an evaluation bar beside it in Analysis (below it on narrow screens), and orientation-aware player names.
- Board navigation stays directly underneath the board. The column beside the board has no surface of its own and holds the current status, notation, and contextual actions.
- New game opens a dialog that shows every choice at once: the side as a king on a board square, and the difficulty as a list that marks its choice like the current move. The difficulty can also be changed directly in Play.
- Analysis places the score, search toggle, principal variation, and search depth above notation. Import and export are available through a disclosure.
- On narrow screens, the board and controls stack before the inspector. Controls, status, and move navigation remain available with touch and keyboard input.

Use the shared chessboard and session APIs for chess state, legal moves, promotion, and engine interaction. Keep game semantics in `src/core` and presentation in `src/page`.
