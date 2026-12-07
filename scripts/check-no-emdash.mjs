#!/usr/bin/env node
// Fails if any tracked or staged text file contains an em dash or en dash.
import { execFileSync } from "node:child_process";
import { readFileSync, existsSync } from "node:fs";
import { extname } from "node:path";

const BANNED = [
  ["\u2014", "em dash"],
  ["\u2013", "en dash"],
];

const BINARY = new Set([
  ".png", ".ico", ".icns", ".jpg", ".jpeg", ".gif", ".webp",
  ".woff", ".woff2", ".ttf", ".otf", ".exe", ".dll", ".pdb", ".zip",
]);

const list = (args) =>
  execFileSync("git", args, { encoding: "utf8" }).split("\n").filter(Boolean);

const files = new Set([
  ...list(["ls-files"]),
  ...list(["diff", "--cached", "--name-only", "--diff-filter=ACMR"]),
  ...list(["ls-files", "--others", "--exclude-standard"]),
]);

let failures = 0;
for (const file of files) {
  if (BINARY.has(extname(file).toLowerCase()) || !existsSync(file)) continue;
  const lines = readFileSync(file, "utf8").split("\n");
  lines.forEach((line, i) => {
    for (const [ch, name] of BANNED) {
      if (line.includes(ch)) {
        console.error(`${file}:${i + 1}: contains an ${name}`);
        failures++;
      }
    }
  });
}

if (failures > 0) {
  console.error(`\n${failures} dash problem(s). Use a comma, colon, period or " - " instead.`);
  process.exit(1);
}
console.log("check-no-emdash: ok");
