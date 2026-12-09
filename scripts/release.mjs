#!/usr/bin/env node
// Builds the release: the NSIS installer and a portable zip, both with fettle-helper.exe next to
// fettle.exe. Output goes to release/. A full LTO build takes a long time on a laptop.
//
//   node scripts/release.mjs
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit", shell: process.platform === "win32" });
const { version } = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));

// The helper first: the installer config bundles it from target/release.
run("cargo", ["build", "--release", "-p", "fettle-helper"]);
run("npx", ["tauri", "build", "--config", "src-tauri/tauri.release.json"]);

const target = join(root, "target", "release");
const out = join(root, "release");
rmSync(out, { recursive: true, force: true });
mkdirSync(out);

const nsis = join(target, "bundle", "nsis");
const installer = readdirSync(nsis).find((f) => f.endsWith("-setup.exe") && f.includes(version));
if (!installer) throw new Error(`no installer for ${version} in ${nsis}`);
copyFileSync(join(nsis, installer), join(out, installer));

const portable = join(out, `fettle_${version}_portable`);
mkdirSync(portable);
for (const exe of ["fettle.exe", "fettle-helper.exe"]) {
  if (!existsSync(join(target, exe))) throw new Error(`missing ${exe}`);
  copyFileSync(join(target, exe), join(portable, exe));
}
run("powershell", [
  "-NoProfile",
  "-Command",
  `Compress-Archive -Path '${portable}\\*' -DestinationPath '${portable}.zip' -Force`,
]);
rmSync(portable, { recursive: true });

console.log(`\nrelease/${installer}\nrelease/fettle_${version}_portable.zip`);
