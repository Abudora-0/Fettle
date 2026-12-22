import assert from "node:assert/strict";
import { test } from "node:test";
import { fitTiles, squarify } from "../src/lib/treemap.ts";

const box = { x: 0, y: 0, w: 520, h: 500 };
const MIN = [92, 60];
// Folder sizes in GB: a typical C: drive, one giant with crumbs, equal ones, a very long tail.
const cases = {
  typical: [41, 32, 14, 8, 7, 4, 3, 2.2, 2, 1.4, 0.6, 0.3, 0.05],
  giant: [500, 1, 0.5, 0.2, 0.1],
  equal: Array(40).fill(3),
  tail: Array.from({ length: 200 }, (_, i) => 100 / (i + 1) ** 1.3),
  single: [7],
};

const overlap = (a, b) =>
  Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x) > 0.01 && Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y) > 0.01;

for (const [name, values] of Object.entries(cases)) {
  test(`${name}: tiles never overlap, stay inside and keep their share`, () => {
    const total = values.reduce((a, b) => a + b, 0);
    const { rects, shown } = fitTiles(values, box, ...MIN);
    rects.forEach((r, i) => {
      assert.ok(r.x >= -0.01 && r.y >= -0.01 && r.x + r.w <= box.w + 0.01 && r.y + r.h <= box.h + 0.01);
      for (const other of rects.slice(i + 1)) assert.ok(!overlap(r, other));
      if (i < shown) {
        if (name !== "equal") assert.ok(r.w >= MIN[0] && r.h >= MIN[1], "every named tile has room for its label");
        assert.ok(Math.abs((r.w * r.h) / (box.w * box.h) - values[i] / total) < 1e-6);
      }
    });
    const area = rects.reduce((a, r) => a + r.w * r.h, 0);
    assert.ok(Math.abs(area - box.w * box.h) < 1);
    assert.ok(rects.length === shown || rects.length === shown + 1);
  });
}

test("a tail that matters gets a label too", () => {
  const { rects, shown } = fitTiles(cases.tail, box, ...MIN);
  const rest = rects[shown];
  assert.ok(rest.w >= MIN[0] && rest.h >= MIN[1]);
});

test("many equal folders still show most of the map by name", () => {
  const { shown } = fitTiles(cases.equal, box, ...MIN);
  assert.ok(shown >= 8, `only ${shown} shown`);
});

test("nothing to show", () => {
  assert.deepEqual(fitTiles([], box, ...MIN), { rects: [], shown: 0 });
  assert.equal(squarify([1, 1], box).length, 2);
});
