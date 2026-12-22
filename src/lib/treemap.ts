// Squarified treemap (Bruls, Huizing, van Wijk).

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

function worst(row: number[], side: number): number {
  const sum = row.reduce((a, b) => a + b, 0);
  const max = Math.max(...row);
  const min = Math.min(...row);
  const s2 = side * side;
  const sum2 = sum * sum;
  return Math.max((s2 * max) / sum2, sum2 / (s2 * min));
}

/** Lays out `values` (sorted large to small) inside the box. Returns rects in input order. */
export function squarify(values: number[], box: Rect): Rect[] {
  const total = values.reduce((a, b) => a + b, 0);
  if (total <= 0) return values.map(() => ({ x: box.x, y: box.y, w: 0, h: 0 }));
  const scale = (box.w * box.h) / total;
  const areas = values.map((v) => v * scale);
  const out: Rect[] = [];

  let free = { ...box };
  let row: number[] = [];
  let i = 0;

  const placeRow = () => {
    const sum = row.reduce((a, b) => a + b, 0);
    const horizontal = free.w >= free.h;
    if (horizontal) {
      // Column on the left of the free space.
      const w = sum / free.h;
      let y = free.y;
      for (const a of row) {
        const h = a / w;
        out.push({ x: free.x, y, w, h });
        y += h;
      }
      free = { x: free.x + w, y: free.y, w: free.w - w, h: free.h };
    } else {
      const h = sum / free.w;
      let x = free.x;
      for (const a of row) {
        const w = a / h;
        out.push({ x, y: free.y, w, h });
        x += w;
      }
      free = { x: free.x, y: free.y + h, w: free.w, h: free.h - h };
    }
    row = [];
  };

  while (i < areas.length) {
    const side = Math.min(free.w, free.h);
    const next = areas[i];
    if (row.length === 0 || worst([...row, next], side) <= worst(row, side)) {
      row.push(next);
      i++;
    } else {
      placeRow();
    }
  }
  if (row.length) placeRow();
  return out;
}

export interface Fitted {
  rects: Rect[];
  /** Values with a tile of their own. When smaller than the input, the last rect holds the rest. */
  shown: number;
}

/**
 * Gives as many values as possible a tile of at least minW x minH, and merges the tail into one.
 * Many equal values may not fit even so, then the tiles are allowed to be smaller.
 */
export function fitTiles(values: number[], box: Rect, minW: number, minH: number, max = 24): Fitted {
  const total = values.reduce((a, b) => a + b, 0);
  for (const relax of [1, 0.75, 0.5, 0]) {
    const big = (r: Rect) => r.w >= minW * relax && r.h >= minH * relax;
    for (let n = Math.min(max, values.length); n > 0; n--) {
      const rest = values.slice(n).reduce((a, b) => a + b, 0);
      const rects = withRest(values.slice(0, n), rest, box);
      // A sliver of a tail may stay blank instead of costing every other tile its place.
      const need = rest < total * 0.02 ? rects.slice(0, n) : rects;
      if (need.every(big)) return { rects, shown: n };
    }
  }
  return { rects: [], shown: 0 };
}

/** Squarify wants large to small, so the merged tail goes in by size and comes out last. */
function withRest(values: number[], rest: number, box: Rect): Rect[] {
  if (rest <= 0) return squarify(values, box);
  const found = values.findIndex((v) => v < rest);
  const at = found < 0 ? values.length : found;
  const rects = squarify([...values.slice(0, at), rest, ...values.slice(at)], box);
  const [tail] = rects.splice(at, 1);
  return [...rects, tail];
}
