import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const appRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const siteDir = path.join(appRoot, "site");

const PAGES = [
  {
    fileName: "index.html",
    outDir: ".",
    route: "/",
    kind: "none",
    sections: [],
    scrollOffset: 64,
    chapterThreshold: 0.08,
  },
  {
    fileName: "itinerary.html",
    outDir: "itinerary",
    route: "/itinerary",
    kind: "content",
    sections: ["beijing", "xian", "dujiangyan", "chengdu", "wushan", "chongqing"],
    scrollOffset: 64,
    chapterThreshold: 0.02,
  },
  {
    fileName: "study.html",
    outDir: "study",
    route: "/study",
    kind: "content",
    sections: ["ch1", "ch2", "ch3", "ch4", "ch5", "ch6", "ch7", "ch8"],
    scrollOffset: 110,
    chapterThreshold: 0.08,
  },
  {
    fileName: "planning.html",
    outDir: "planning",
    route: "/planning",
    kind: "planning",
    sections: ["overview", "weather", "packing", "beijing", "xian", "dujiangyan", "chengdu", "wushan", "chongqing"],
    scrollOffset: 64,
    chapterThreshold: 0.08,
  },
  {
    fileName: "index-archive.html",
    outDir: "archive",
    route: "/archive",
    kind: "archive",
    sections: [],
    scrollOffset: 64,
    chapterThreshold: 0.08,
  },
];

const linkMap = {
  "index.html": "/",
  "itinerary.html": "/itinerary",
  "study.html": "/study",
  "planning.html": "/planning",
  "index-archive.html": "/archive",
};

function copyDir(src, dest) {
  fs.mkdirSync(dest, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const srcPath = path.join(src, entry.name);
    const destPath = path.join(dest, entry.name);
    if (entry.isDirectory()) {
      copyDir(srcPath, destPath);
    } else if (entry.isFile()) {
      fs.copyFileSync(srcPath, destPath);
    }
  }
}

function transformMarkup(html) {
  return html
    .replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, "")
    .replace(/\s+onclick="goTo\('([^']+)'\)"/g, ' data-go-to="$1"')
    .replace(/\shref="(index\.html|itinerary\.html|study\.html|planning\.html|index-archive\.html)(#[^"]*)?"/g, (_m, href, hash) => ` href="${linkMap[href]}${hash ?? ""}"`)
    .replace(/\s(src|href)="images\/([^"]+)"/g, ' $1="/images/$2"')
    .replace(/\shref="originalpdfs\/([^"]+)"/g, ' href="/originalpdfs/$1"')
    .replace(/\shref="styles\.css"/g, ' href="/styles.css"')
    .replace(/\shref="fonts\/fonts\.css"/g, ' href="/fonts/fonts.css"');
}

function buildPageHtml(html, page) {
  let out = transformMarkup(html);
  const bodyAttrs =
    ` data-page-kind="${page.kind}"` +
    ` data-sections='${JSON.stringify(page.sections)}'` +
    ` data-scroll-offset="${page.scrollOffset}"` +
    ` data-chapter-threshold="${page.chapterThreshold}"`;
  out = out.replace(/<body([^>]*)>/i, `<body$1${bodyAttrs}>`);
  out = out.replace(/<\/body>/i, '  <script src="/site.js" defer></script>\n</body>');
  return out;
}

const SITE_JS = `/* Chinahols static site runtime — vanilla port of LegacyPageClient.tsx */
(function () {
  "use strict";

  var body = document.body;
  var kind = body.getAttribute("data-page-kind") || "none";
  var sections = [];
  try {
    sections = JSON.parse(body.getAttribute("data-sections") || "[]");
  } catch (err) {
    sections = [];
  }
  var scrollOffset = parseFloat(body.getAttribute("data-scroll-offset") || "64");
  var chapterThreshold = parseFloat(body.getAttribute("data-chapter-threshold") || "0.08");

  /* [data-go-to] smooth scrolling */
  Array.prototype.forEach.call(document.querySelectorAll("[data-go-to]"), function (button) {
    button.addEventListener("click", function () {
      var targetId = button.getAttribute("data-go-to");
      if (!targetId) return;
      var target = document.getElementById(targetId);
      if (!target) return;
      window.scrollTo({
        top: target.getBoundingClientRect().top + window.scrollY - scrollOffset,
        behavior: "smooth",
      });
    });
  });

  if (kind === "archive") {
    var cards = Array.prototype.slice.call(document.querySelectorAll(".option-card"));
    var itineraries = Array.prototype.slice.call(document.querySelectorAll(".itinerary"));
    var ctaButtons = Array.prototype.slice.call(document.querySelectorAll(".cta-btn[data-route]"));

    function switchRoute(routeId) {
      cards.forEach(function (card) {
        card.classList.toggle("active", card.getAttribute("data-route") === routeId);
      });
      itineraries.forEach(function (itinerary) {
        var id = itinerary.id.replace("route-", "");
        itinerary.classList.toggle("visible", id === routeId);
      });
    }

    cards.forEach(function (card) {
      card.addEventListener("click", function () {
        var route = card.getAttribute("data-route");
        if (route) switchRoute(route);
      });
    });

    ctaButtons.forEach(function (button) {
      button.addEventListener("click", function (event) {
        event.preventDefault();
        var route = button.getAttribute("data-route");
        if (!route) return;
        switchRoute(route);
        var target = document.getElementById("route-" + route);
        if (target) target.scrollIntoView({ behavior: "smooth", block: "start" });
      });
    });

    var fadeElements = Array.prototype.slice.call(document.querySelectorAll(".fade-in"));
    if ("IntersectionObserver" in window) {
      var fadeObserver = new IntersectionObserver(
        function (entries) {
          entries.forEach(function (entry) {
            if (entry.isIntersecting) {
              entry.target.classList.add("is-visible");
              fadeObserver.unobserve(entry.target);
            }
          });
        },
        { threshold: 0.15, rootMargin: "0px 0px -40px 0px" }
      );
      fadeElements.forEach(function (element) { fadeObserver.observe(element); });
    } else {
      fadeElements.forEach(function (element) { element.classList.add("is-visible"); });
    }

    var scrollHint = document.querySelector(".hero-scroll-hint");
    if (scrollHint) {
      scrollHint.addEventListener("click", function () {
        var routes = document.getElementById("routes");
        if (routes) routes.scrollIntoView({ behavior: "smooth" });
      });
    }
  }

  if (kind === "content" || kind === "planning") {
    var chapters = Array.prototype.slice.call(document.querySelectorAll(".chapter"));
    if ("IntersectionObserver" in window) {
      var chapterObserver = new IntersectionObserver(
        function (entries) {
          entries.forEach(function (entry) {
            if (entry.isIntersecting) {
              entry.target.classList.add("visible");
              chapterObserver.unobserve(entry.target);
            }
          });
        },
        { threshold: chapterThreshold }
      );
      chapters.forEach(function (chapter) { chapterObserver.observe(chapter); });
    } else {
      chapters.forEach(function (chapter) { chapter.classList.add("visible"); });
    }

    if (sections.length > 0) {
      var navButtons = Array.prototype.slice.call(document.querySelectorAll(".sh-btn"));
      var onScroll = function () {
        var current = "";
        sections.forEach(function (id) {
          var element = document.getElementById(id);
          if (element && window.scrollY >= element.offsetTop - 80) current = id;
        });
        navButtons.forEach(function (button, index) {
          button.classList.toggle("active", sections[index] === current);
        });
      };
      window.addEventListener("scroll", onScroll, { passive: true });
      onScroll();
    }
  }

  if (kind === "planning") {
    var storageKey = "chinahols-planning-checklist-v1";
    var checklistItems = Array.prototype.slice.call(document.querySelectorAll(".packing-check input[type='checkbox']"));
    var checklistLabels = checklistItems
      .map(function (item) { return item.closest(".packing-check"); })
      .filter(Boolean);
    var completeEl = document.getElementById("checklist-complete");
    var remainingEl = document.getElementById("checklist-remaining");
    var filterButtons = Array.prototype.slice.call(document.querySelectorAll(".checklist-filter"));
    var resetButton = document.querySelector(".checklist-reset");
    var currentFilter = "all";

    function readState() {
      try {
        return JSON.parse(window.localStorage.getItem(storageKey) || "{}");
      } catch (err) {
        return {};
      }
    }

    function saveState(state) {
      try {
        window.localStorage.setItem(storageKey, JSON.stringify(state));
      } catch (err) {
        /* storage unavailable */
      }
    }

    var state = readState();

    function updateSummary() {
      var complete = checklistItems.filter(function (item) { return item.checked; }).length;
      if (completeEl) completeEl.textContent = String(complete);
      if (remainingEl) remainingEl.textContent = String(checklistItems.length - complete);
    }

    function applyFilter() {
      checklistLabels.forEach(function (label) {
        var input = label.querySelector("input");
        var checked = !!(input && input.checked);
        var hide = currentFilter === "remaining" ? checked : currentFilter === "done" ? !checked : false;
        label.classList.toggle("is-hidden", hide);
        label.classList.toggle("is-done", checked);
      });
      filterButtons.forEach(function (button) {
        button.classList.toggle("is-active", button.getAttribute("data-filter") === currentFilter);
      });
    }

    function sync() {
      checklistItems.forEach(function (item) {
        item.checked = Boolean(state[item.id]);
      });
      updateSummary();
      applyFilter();
    }

    checklistItems.forEach(function (item) {
      item.addEventListener("change", function () {
        state[item.id] = item.checked;
        saveState(state);
        sync();
      });
    });

    filterButtons.forEach(function (button) {
      button.addEventListener("click", function () {
        currentFilter = button.getAttribute("data-filter") || "all";
        applyFilter();
      });
    });

    if (resetButton) {
      resetButton.addEventListener("click", function () {
        if (window.confirm("Reset the whole packing checklist?")) {
          state = {};
          saveState(state);
          sync();
        }
      });
    }

    sync();
  }
})();
`;

function verifyBuiltPages() {
  const missing = [];
  const checked = [];
  const crossAppRoutes = new Set(["/wesplit/"]);

  for (const page of PAGES) {
    const htmlPath = path.join(siteDir, page.outDir, "index.html");
    const html = fs.readFileSync(htmlPath, "utf8");
    const refs = html.match(/(?:\s(?:src|href))="(\/[^"]*)"/g) || [];
    for (const ref of refs) {
      const url = ref.slice(ref.indexOf('"') + 1, -1);
      if (url.startsWith("//") || crossAppRoutes.has(url)) continue;
      const pathname = url.split("#")[0].split("?")[0];
      if (!pathname) continue;
      let filePath;
      if (pathname === "/") {
        filePath = path.join(siteDir, "index.html");
      } else if (PAGES.some((p) => p.route === pathname)) {
        filePath = path.join(siteDir, pathname.slice(1), "index.html");
      } else {
        filePath = path.join(siteDir, pathname);
      }
      checked.push(pathname);
      if (!fs.existsSync(filePath)) missing.push(`${page.route} -> ${url}`);
    }
  }

  return { checked: checked.length, missing };
}

function main() {
  fs.rmSync(siteDir, { recursive: true, force: true });
  fs.mkdirSync(siteDir, { recursive: true });

  for (const page of PAGES) {
    const src = path.join(appRoot, page.fileName);
    if (!fs.existsSync(src)) {
      console.error(`Missing source page: ${page.fileName}`);
      process.exit(1);
    }
    const html = fs.readFileSync(src, "utf8");
    const outDir = path.join(siteDir, page.outDir);
    fs.mkdirSync(outDir, { recursive: true });
    fs.writeFileSync(path.join(outDir, "index.html"), buildPageHtml(html, page));
    console.log(`built ${page.route}  <-  ${page.fileName}  (kind=${page.kind})`);
  }

  fs.copyFileSync(path.join(appRoot, "styles.css"), path.join(siteDir, "styles.css"));
  console.log("copied /styles.css");

  const imageSrc = path.join(appRoot, "images");
  copyDir(imageSrc, path.join(siteDir, "images"));
  console.log(`copied /images/ (${fs.readdirSync(path.join(siteDir, "images")).length} files)`);

  const pdfSrc = path.join(appRoot, "originalpdfs");
  copyDir(pdfSrc, path.join(siteDir, "originalpdfs"));
  console.log(`copied /originalpdfs/ (${fs.readdirSync(path.join(siteDir, "originalpdfs")).length} files)`);

  const fontsSrc = path.join(appRoot, "fonts");
  copyDir(fontsSrc, path.join(siteDir, "fonts"));
  console.log(`copied /fonts/ (${fs.readdirSync(path.join(siteDir, "fonts")).length} files)`);

  fs.writeFileSync(path.join(siteDir, "site.js"), SITE_JS);
  console.log("wrote /site.js");

  const { checked, missing } = verifyBuiltPages();
  if (missing.length > 0) {
    console.error(`\nBroken local references (${missing.length}):`);
    missing.forEach((m) => console.error(`  ${m}`));
    process.exit(1);
  }
  console.log(`\nverified ${checked} local references across ${PAGES.length} pages — zero broken asset paths`);
}

main();
