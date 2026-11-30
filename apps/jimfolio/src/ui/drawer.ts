import type { GarageStation } from "../garage/types";
import { button, el, externalLink } from "./dom";
import { icon } from "./icons";

export interface ProjectDrawerHandle {
  root: HTMLElement;
  show: (station: GarageStation) => void;
  close: () => void;
  isOpen: () => boolean;
}

const categoryLabels = {
  farm: "MATT'S FARM",
  shipped: "SHIPPED // OUT IN THE WILD",
  beach: "SAM'S BEACH · VIETNAM",
  bar: "NORDY'S CONTAINER BAR",
  experiment: "",
};

function actionLabel(station: GarageStation): string {
  if (station.id === "matt-preparingforai") return "Listen to Podcast ↗";
  if (station.id === "matt-descartwright") return "Visit Gallery ↗";
  if (station.id === "sam-browzr") return "Visit Browzr ↗";
  if (station.category === "farm") return "Visit Site ↗";
  if (station.category === "shipped") return "Visit Live Site ↗";
  return "Launch App ↗";
}

export function createProjectDrawer(onClose: () => void): ProjectDrawerHandle {
  const root = el("div", "drawer-root");
  root.hidden = true;
  const backdrop = el("button", "drawer-backdrop");
  backdrop.type = "button";
  backdrop.setAttribute("aria-label", "Dismiss project details");
  backdrop.addEventListener("click", onClose);
  const aside = el("aside", "project-drawer");
  aside.setAttribute("role", "dialog");
  aside.setAttribute("aria-modal", "false");
  const closeButton = button("icon-button drawer-close", "Close project details", onClose);
  closeButton.replaceChildren(icon("x", 16));
  closeButton.setAttribute("aria-label", "Close project details");
  const content = el("div", "drawer-content");
  const footer = el("div", "drawer-footer");
  aside.append(closeButton, content, footer);
  root.append(backdrop, aside);
  let open = false;

  const close = () => {
    if (!open) return;
    open = false;
    root.classList.remove("is-open");
    window.setTimeout(() => {
      if (!open) root.hidden = true;
    }, 240);
  };

  const show = (station: GarageStation) => {
    open = true;
    root.hidden = false;
    aside.setAttribute("aria-label", `${station.name} project details`);
    content.replaceChildren();
    footer.replaceChildren();

    const badges = el("div", "drawer-badges");
    const category = el("span", `status-badge category-${station.category}`);
    if (station.category !== "experiment") {
      category.append(el("span", "status-dot"));
      category.append(document.createTextNode(categoryLabels[station.category]));
    } else {
      category.textContent = station.tag;
      category.style.color = station.accentHex;
      category.style.borderColor = `${station.accentHex}66`;
    }
    badges.append(category);
    if (station.domainLabel) badges.append(el("span", "domain-badge", station.domainLabel));
    content.append(badges);
    content.append(el("h2", "drawer-title", station.name));
    content.append(el("p", "drawer-prop-label", station.propLabel));
    const tagline = el("p", "drawer-tagline", station.tagline);
    tagline.style.color = station.accentHex;
    content.append(tagline);
    content.append(el("p", "drawer-description", station.description));

    if (station.status404) {
      content.append(el("div", "drawer-notice notice-error", "404 — Live URL pending from Matt"));
    } else if (station.isHangout) {
      const notice = el("div", "drawer-notice notice-hangout");
      notice.append(el("span", "mini-badge", "Hangout Spot"));
      notice.append(el("p", "", station.badgeNote ?? "Pull up a seat and stay a while."));
      content.append(notice);
    } else if (station.category === "farm" && station.badgeNote) {
      content.append(el("div", "drawer-notice notice-farm", station.badgeNote));
    }

    if (station.tech.length) {
      const tech = el("section", "drawer-tech");
      tech.append(el("h3", "", "Tech Stack"));
      const chips = el("div", "chip-list");
      station.tech.forEach((item) => chips.append(el("span", "chip", item)));
      tech.append(chips);
      content.append(tech);
    }
    if (station.privateAuth) {
      const notice = el("div", "drawer-notice notice-private");
      notice.append(icon("lock", 15));
      const copy = el("div");
      copy.append(el("strong", "", "Private Access (BasicAuth)"));
      copy.append(el("p", "", "Ask Jim for credentials before launching."));
      notice.append(copy);
      content.append(notice);
    }

    if (station.status404) {
      const pending = button("drawer-action action-disabled", "404 — URL Coming Soon");
      pending.disabled = true;
      footer.append(pending);
    } else if (station.isHangout) {
      footer.append(button(`drawer-action action-${station.category}`, "Pull Up a Seat", onClose));
    } else {
      footer.append(externalLink(station.url, actionLabel(station), `drawer-action action-${station.category}`));
    }
    footer.append(button("drawer-back", "Step Back (Esc)", onClose));
    requestAnimationFrame(() => root.classList.add("is-open"));
  };

  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && open) {
      event.preventDefault();
      onClose();
    }
  });

  return { root, show, close, isOpen: () => open };
}
