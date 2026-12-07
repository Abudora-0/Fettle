#!/usr/bin/env node
// Rejects commit messages that credit a tool or contain banned dashes.
import { readFileSync } from "node:fs";

const file = process.argv[2];
const msg = readFileSync(file, "utf8")
  .split("\n")
  .filter((line) => !line.startsWith("#"))
  .join("\n");

const problems = [];
if (/co-authored-by|claude|anthropic|generated with|\bAI\b/i.test(msg)) {
  problems.push("message mentions an assistant, co-author or generator");
}
if (/[\u2013\u2014]/.test(msg)) {
  problems.push("message contains an em or en dash");
}
const subject = msg.split("\n")[0].trim();
if (subject.length === 0) problems.push("empty subject line");
if (subject.length >= 60) problems.push(`subject is ${subject.length} chars, keep it under 60`);

if (problems.length > 0) {
  for (const p of problems) console.error(`commit-msg: ${p}`);
  process.exit(1);
}
