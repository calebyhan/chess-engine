// What both pages draw: matches as bars, and boards.
const number = new Intl.NumberFormat("en-US");
export const count = (n) => number.format(n);

export function element(tag, attributes = {}, ...children) {
  const svg = ["svg", "g", "rect", "use", "text", "line", "path", "circle"].includes(tag);
  const node = svg ? document.createElementNS("http://www.w3.org/2000/svg", tag) : document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.append(...children);
  return node;
}

export function bar(wins, draws, losses) {
  const node = element("div", { class: "bar", role: "img", "aria-label": `${count(wins)} won, ${count(draws)} drawn, ${count(losses)} lost` });
  for (const [kind, n] of [["w", wins], ["d", draws], ["l", losses]])
    if (n) node.append(element("span", { class: kind, style: `flex: ${n} 0 0` }));
  node.title = node.getAttribute("aria-label");
  return node;
}

const SIZE = 40;
/** Draws the first field of a FEN. `move` and `arrow` are squares such as "e2e4". */
export function board(svg, position, { black = false, move = "", arrow = "" } = {}) {
  const place = (file, rank) => [(black ? 7 - file : file) * SIZE, (black ? rank : 7 - rank) * SIZE];
  const square = (name) => place(name.charCodeAt(0) - 97, name[1] - 1);
  const parts = [];
  for (let rank = 0; rank < 8; rank++)
    for (let file = 0; file < 8; file++) {
      const [x, y] = place(file, rank);
      parts.push(element("rect", { x, y, width: SIZE, height: SIZE, fill: (file + rank) % 2 ? "var(--light-square)" : "var(--dark-square)" }));
    }
  for (const name of move ? [move.slice(0, 2), move.slice(2, 4)] : []) {
    const [x, y] = square(name);
    parts.push(element("rect", { x, y, width: SIZE, height: SIZE, fill: "var(--last-move)", opacity: 0.55 }));
  }
  for (let i = 0; i < 8; i++) {
    const rank = black ? i : 7 - i, file = black ? 7 - i : i;
    parts.push(element("text", { x: 2.5, y: i * SIZE + 9, fill: i % 2 ? "#eef4f8" : "#55738b" }, String(rank + 1)));
    parts.push(element("text", { x: (i + 1) * SIZE - 2.5, y: 8 * SIZE - 3, "text-anchor": "end", fill: i % 2 ? "#55738b" : "#eef4f8" }, "abcdefgh"[file]));
  }
  position.split("/").forEach((row, i) => {
    let file = 0;
    for (const c of row) {
      if (c >= "1" && c <= "8") { file += Number(c); continue; }
      const [x, y] = place(file++, 7 - i);
      parts.push(element("use", { href: `pieces.svg#${c === c.toLowerCase() ? "b" : "w"}${c.toLowerCase()}`, x, y }));
    }
  });
  if (arrow) {
    const [a, b] = [square(arrow.slice(0, 2)), square(arrow.slice(2, 4))].map(([x, y]) => [x + SIZE / 2, y + SIZE / 2]);
    const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const angle = Math.atan2(b[1] - a[1], b[0] - a[0]) * 180 / Math.PI;
    parts.push(element("path", {
      d: `M8 -3.5H${length - 14}V-10L${length + 2} 0L${length - 14} 10V3.5H8Z`,
      transform: `translate(${a}) rotate(${angle})`, fill: "var(--engine-move)", opacity: 0.9,
    }));
  }
  svg.setAttribute("viewBox", "0 0 320 320");
  svg.replaceChildren(...parts);
}
