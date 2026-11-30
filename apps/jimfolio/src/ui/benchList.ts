import type { GarageStation, StationCategory } from "../garage/types";
import { button, el, externalLink } from "./dom";
import { icon } from "./icons";

export interface BenchListHandle {
  root: HTMLElement;
  setOpen: (open: boolean) => void;
  isOpen: () => boolean;
}

const sections: Array<{ category: StationCategory; title: string; className: string }> = [
  { category: "shipped", title: "SHIPPED // OUT IN THE WILD", className: "bench-shipped" },
  { category: "experiment", title: "ON THE BENCH // GARAGE EXPERIMENTS", className: "bench-experiments" },
  { category: "farm", title: "NEXT DOOR // MATT'S FARM", className: "bench-farm" },
  { category: "beach", title: "WEST LANE // SAM'S BEACH — VIETNAM", className: "bench-beach" },
  { category: "bar", title: "FAR WEST // NORDY'S BAR", className: "bench-bar" },
];

function cardAction(station: GarageStation): string {
  if (station.id === "matt-preparingforai") return "Listen to Podcast";
  if (station.id === "matt-descartwright") return "Visit Gallery";
  if (station.category === "farm") return "Visit Site";
  if (station.category === "shipped") return "Visit Live Site";
  if (station.category === "beach" || station.category === "bar") return "Visit Site";
  return "Launch App";
}

function createCard(station: GarageStation): HTMLElement {
  const card = el("article", `station-card card-${station.category}`);
  const top = el("div", "card-top");
  const domain = el("span", "card-domain", station.domainLabel ?? station.tag);
  domain.style.color = station.accentHex;
  domain.style.borderColor = `${station.accentHex}55`;
  top.append(domain);
  const flags = el("div", "card-flags");
  if (station.status404) flags.append(el("span", "error-badge", "404"));
  if (station.privateAuth) flags.append(el("span", "private-badge", "Private"));
  if (station.isHangout) flags.append(el("span", "mini-badge", "Hangout Spot"));
  top.append(flags);
  card.append(top);
  card.append(el("h3", "", station.name));
  const tagline = el("p", "card-tagline", station.tagline);
  tagline.style.color = station.accentHex;
  card.append(tagline);
  card.append(el("p", "card-description", station.description));
  if (station.tech.length) {
    const chips = el("div", "card-tech");
    station.tech.forEach((item) => chips.append(el("span", "", item)));
    card.append(chips);
  }
  if (station.status404) {
    const pending = button("card-action action-disabled", "404 — URL Pending");
    pending.disabled = true;
    card.append(pending);
  } else if (station.url) {
    const link = externalLink(station.url, `${cardAction(station)} ↗`, "card-action");
    card.append(link);
  }
  return card;
}

export function createBenchList(
  stations: GarageStation[],
  onClose?: () => void,
  isWebGLFallback = false,
): BenchListHandle {
  const root = el("div", isWebGLFallback ? "bench-list bench-fallback" : "bench-list bench-modal");
  if (!isWebGLFallback) root.hidden = true;
  if (onClose && !isWebGLFallback) {
    root.addEventListener("click", (event) => {
      if (event.target === root) onClose();
    });
  }
  const shell = el("div", "bench-shell");
  const header = el("header", "bench-header");
  const heading = el("div");
  heading.append(el("p", "eyebrow", "Jim's Garage"));
  heading.append(el("h1", "", "Bench List"));
  header.append(heading);
  if (onClose && !isWebGLFallback) {
    const back = button("pill back-button", "Back to 3D Garage (Esc / L)", onClose);
    back.prepend(icon("arrow-left", 14));
    header.append(back);
  }
  shell.append(header);
  if (isWebGLFallback) {
    shell.append(el("p", "fallback-copy", "Your browser couldn't start WebGL2, so here's the workbench directory in flat form. Everything on the bench is still one click away."));
  }
  const controls = el("div", "bench-controls");
  const searchWrap = el("label", "search-wrap");
  searchWrap.append(icon("search", 15));
  const search = el("input");
  search.type = "search";
  search.placeholder = "Search the bench…";
  search.setAttribute("aria-label", "Search stations");
  searchWrap.append(search);
  controls.append(searchWrap);
  const tagList = el("div", "tag-list");
  controls.append(tagList);
  shell.append(controls);
  const main = el("main", "bench-main");
  shell.append(main);
  const footer = el("footer", "bench-footer");
  const about = el("div");
  about.append(el("h2", "", "About"));
  about.append(el("p", "", "Jim's Garage — Experiments, tools & side builds by Jimmy Rhodes."));
  const contact = el("div");
  contact.append(el("h2", "", "Contact"));
  contact.append(externalLink("mailto:jim@jimsgarage.dev", "jim@jimsgarage.dev", "contact-link"));
  contact.append(externalLink("https://github.com/vincerhodes", "github.com/vincerhodes", "contact-link"));
  footer.append(about, contact);
  shell.append(footer);
  root.append(shell);

  let open = isWebGLFallback;
  let activeTag = "All";
  const tags = ["All", ...Array.from(new Set(stations.map((station) => station.tag)))];
  tags.forEach((tag) => {
    const filter = button("tag-filter", tag, () => {
      activeTag = tag;
      tagList.querySelectorAll("button").forEach((item) => {
        item.setAttribute("aria-pressed", String(item.textContent === activeTag));
      });
      render();
    });
    filter.setAttribute("aria-pressed", String(tag === activeTag));
    tagList.append(filter);
  });

  const render = () => {
    const needle = search.value.trim().toLowerCase();
    const filtered = stations.filter((station) => {
      if (activeTag !== "All" && station.tag !== activeTag) return false;
      if (!needle) return true;
      return [station.name, station.domainLabel ?? "", station.tag, station.tagline, station.description, ...station.tech]
        .join(" ").toLowerCase().includes(needle);
    });
    main.replaceChildren();
    sections.forEach((section) => {
      const matches = filtered.filter((station) => station.category === section.category);
      if (!matches.length) return;
      const group = el("section", `bench-section ${section.className}`);
      group.append(el("h2", "", `${section.title} (${matches.length})`));
      const grid = el("div", "station-grid");
      matches.forEach((station) => grid.append(createCard(station)));
      group.append(grid);
      main.append(group);
    });
    if (!filtered.length) main.append(el("p", "empty-state", "Nothing on the bench matches that search."));
  };
  search.addEventListener("input", render);
  render();

  const setOpen = (next: boolean) => {
    open = next;
    root.hidden = !next;
    if (next) {
      root.classList.add("is-open");
      window.setTimeout(() => search.focus(), 50);
    } else {
      root.classList.remove("is-open");
    }
  };
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && open && onClose && !isWebGLFallback) onClose();
  });
  return { root, setOpen, isOpen: () => open };
}
