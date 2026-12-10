#!/usr/bin/env node
// Builds the release: the signed NSIS installer, latest.json for automatic updates and a portable
// zip, both builds with fettle-helper.exe next to fettle.exe. Output goes to release/. A full LTO
// build takes a long time on a laptop.
//
// Signing needs fettle's private key: ~/.tauri/fettle.key, or TAURI_SIGNING_PRIVATE_KEY (and
// TAURI_SIGNING_PRIVATE_KEY_PASSWORD if it has one).
//
//   node scripts/release.mjs
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit", shell: process.platform === "win32" });
const { version } = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));

if (!process.env.TAURI_SIGNING_PRIVATE_KEY) {
  const key = join(homedir(), ".tauri", "fettle.key");
  if (!existsSync(key)) throw new Error(`no signing key at ${key}, installed copies could not update`);
  process.env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(key, "utf8");
}
process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";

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

// What installed copies read to learn about this version. Upload it with the installer.
const latest = {
  version,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature: readFileSync(join(nsis, `${installer}.sig`), "utf8"),
      url: `https://github.com/Abudora-0/Fettle/releases/download/v${version}/${installer}`,
    },
  },
};
writeFileSync(join(out, "latest.json"), JSON.stringify(latest, null, 2) + "\n");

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

console.log(`\nrelease/${installer}\nrelease/latest.json\nrelease/fettle_${version}_portable.zip`);
console.log(`\nPublish with:\n  gh release create v${version} release/*`);
