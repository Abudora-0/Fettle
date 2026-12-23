const REPO = "Abudora-0/Fettle";

// The header mark charges as you scroll, like the battery ring in the app.
const ring = document.getElementById("ring");
function charge() {
  const max = document.documentElement.scrollHeight - innerHeight;
  const p = max > 0 ? Math.min(scrollY / max, 1) : 0;
  ring.setAttribute("stroke-dasharray", `${(25 + p * 75).toFixed(1)} 100`);
}
addEventListener("scroll", charge, { passive: true });
charge();

// Folder tabs: real tablist with arrow key support.
const folder = document.querySelector(".folder");
const tabs = [...folder.querySelectorAll('[role="tab"]')];
const panels = [...folder.querySelectorAll('[role="tabpanel"]')];
const panelBox = folder.querySelector(".folder-panel");

function select(i, focus) {
  tabs.forEach((t, n) => {
    const on = n === i;
    t.setAttribute("aria-selected", String(on));
    t.tabIndex = on ? 0 : -1;
    panels[n].hidden = !on;
  });
  folder.dataset.active = String(i);
  panelBox.style.setProperty("--panel", getComputedStyle(tabs[i]).getPropertyValue("--tab"));
  if (focus) tabs[i].focus();
}
tabs.forEach((t, i) => {
  t.addEventListener("click", () => select(i));
  t.addEventListener("keydown", (e) => {
    const last = tabs.length - 1;
    const next = { ArrowRight: i === last ? 0 : i + 1, ArrowLeft: i === 0 ? last : i - 1, Home: 0, End: last }[e.key];
    if (next !== undefined) {
      e.preventDefault();
      select(next, true);
    }
  });
});

// Reveal on scroll.
const items = document.querySelectorAll(".head, .stat, .cards article, .dl-card, .releases");
items.forEach((el) => el.classList.add("reveal"));
if ("IntersectionObserver" in window) {
  const io = new IntersectionObserver(
    (entries) => entries.forEach((e) => {
      if (e.isIntersecting) {
        e.target.classList.add("in");
        io.unobserve(e.target);
      }
    }),
    { threshold: 0.12 },
  );
  items.forEach((el) => io.observe(el));
} else {
  items.forEach((el) => el.classList.add("in"));
}

// Releases come from GitHub. The static markup stays if the request fails.
const mb = (n) => (n / 1048576).toFixed(1) + " MB";
const $ = (id) => document.getElementById(id);

// Release notes are markdown. Only paragraphs and lists are used in them.
function notes(markdown) {
  const plain = (line) => line.replace(/\*\*|`/g, "").replace(/\[([^\]]+)\]\([^)]+\)/g, "$1");
  const out = [];
  for (const line of markdown.split(/\r?\n/).map((l) => l.trim())) {
    if (!line || line.startsWith("#") || /^https?:/.test(line)) continue;
    const item = /^[-*] /.test(line);
    if (item && out.at(-1)?.tagName !== "UL") out.push(document.createElement("ul"));
    const el = document.createElement(item ? "li" : "p");
    el.textContent = plain(item ? line.slice(2) : line);
    if (item) out.at(-1).append(el);
    else out.push(el);
  }
  return out;
}

async function loadReleases() {
  const res = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=8`, {
    headers: { Accept: "application/vnd.github+json" },
  });
  if (!res.ok) return;
  const releases = (await res.json()).filter((r) => !r.draft && !r.prerelease);
  if (!releases.length) return;

  const latest = releases[0];
  const installer = latest.assets.find((a) => a.name.endsWith("-setup.exe"));
  const portable = latest.assets.find((a) => a.name.endsWith("_portable.zip"));
  const version = latest.tag_name.replace(/^v/, "");
  $("dl-version").textContent = version;
  if (installer) {
    $("dl-installer").href = installer.browser_download_url;
    $("dl-installer-size").textContent = mb(installer.size);
    $("hero-dl").href = installer.browser_download_url;
    $("hero-meta").textContent = `Version ${version}, ${mb(installer.size)} installer, no admin needed.`;
  }
  if (portable) {
    $("dl-portable").href = portable.browser_download_url;
    $("dl-portable-size").textContent = mb(portable.size);
  }

  const list = $("release-list");
  list.replaceChildren(
    ...releases.map((r) => {
      const li = document.createElement("li");
      li.className = "release";
      const head = document.createElement("div");
      head.className = "r-head";
      const name = document.createElement("b");
      name.textContent = r.name || r.tag_name;
      const date = document.createElement("span");
      date.className = "r-date";
      date.textContent = new Date(r.published_at).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
      head.append(name, date);
      li.append(head);
      li.append(...notes(r.body || ""));
      const assets = document.createElement("div");
      assets.className = "r-assets";
      const files = r.assets.filter((a) => /\.(exe|zip)$/.test(a.name));
      files.forEach((a) => {
        const link = document.createElement("a");
        link.href = a.browser_download_url;
        link.textContent = `${a.name.endsWith(".zip") ? "Portable zip" : "Installer"}, ${mb(a.size)}`;
        assets.append(link);
      });
      li.append(assets);
      return li;
    }),
  );
}
loadReleases().catch(() => {});
