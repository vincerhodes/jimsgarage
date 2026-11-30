export type IconName =
  | "car" | "door-open" | "door-closed" | "grid" | "info" | "moon" | "sun"
  | "volume" | "volume-x" | "x" | "lock" | "search" | "arrow-left" | "arrow-up-right";

const paths: Record<IconName, string[]> = {
  car: ["M5 17h14", "M6 17v2", "M18 17v2", "M3 11l2-5h14l2 5v6H3z", "M5 11h14", "M7 14h.01", "M17 14h.01"],
  "door-open": ["M3 21h18", "M5 21V3h10v18", "M9 12h.01", "M15 6l6 2v13h-6"],
  "door-closed": ["M3 21h18", "M5 21V3h14v18", "M15 12h.01"],
  grid: ["M4 4h6v6H4z", "M14 4h6v6h-6z", "M4 14h6v6H4z", "M14 14h6v6h-6z"],
  info: ["M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20", "M12 10v6", "M12 7h.01"],
  moon: ["M21 12.8A9 9 0 1 1 11.2 3 7 7 0 0 0 21 12.8"],
  sun: ["M12 4V2", "M12 22v-2", "M4 12H2", "M22 12h-2", "M5.6 5.6 4.2 4.2", "M19.8 19.8l-1.4-1.4", "M18.4 5.6l1.4-1.4", "M4.2 19.8l1.4-1.4", "M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10"],
  volume: ["M11 5 6 9H2v6h4l5 4z", "M15 9a4 4 0 0 1 0 6", "M18 6a8 8 0 0 1 0 12"],
  "volume-x": ["M11 5 6 9H2v6h4l5 4z", "m16 9 5 5", "m21 9-5 5"],
  x: ["m6 6 12 12", "m18 6-12 12"],
  lock: ["M5 11h14v10H5z", "M8 11V7a4 4 0 0 1 8 0v4"],
  search: ["M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14", "m20 20-4-4"],
  "arrow-left": ["m15 18-6-6 6-6", "M9 12h12"],
  "arrow-up-right": ["M7 17 17 7", "M7 7h10v10"],
};

export function icon(name: IconName, size = 14): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "2");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  for (const data of paths[name]) {
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", data);
    svg.append(path);
  }
  return svg;
}
