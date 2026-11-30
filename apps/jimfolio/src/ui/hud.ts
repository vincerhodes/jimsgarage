import { FARM_STATIONS, NORDY_STATIONS, SAM_STATIONS } from "../apps";
import type {
  BuildingId,
  GarageStage,
  LightingMode,
  ProjectedLabel,
  StationId,
  VehicleId,
  ViewPreset,
} from "../garage/types";
import { button, el } from "./dom";
import { icon, type IconName } from "./icons";

const BUILDING_ORDER: BuildingId[] = ["nordy", "sam", "jim", "matt"];
const BUILDING_META = {
  nordy: { name: "NORDY'S BAR", displayName: "Nordy's Bar", shortName: "Nordy's", suffix: ".bar", open: "Open Hatch", noun: "hatch" },
  sam: { name: "SAM'S BEACH", displayName: "Sam's Beach", shortName: "Sam's", suffix: ".vn", open: "Open Beach Hut", noun: "beach hut" },
  jim: { name: "JIM'S GARAGE", displayName: "Jim's Garage", shortName: "Jim's", suffix: ".dev", open: "Open Garage", noun: "garage" },
  matt: { name: "MATT'S FARM", displayName: "Matt's Farm", shortName: "Matt's", suffix: ".farm", open: "Open Barn", noun: "barn" },
} as const;

const QUICK_DOCK = {
  experiment: [
    ["predictr", "Predictr"], ["decompgames", "DecompGames"], ["plannr", "Plannr"],
    ["crema", "Crema"], ["pantry", "Pantry"], ["chinahols", "China Holidays"],
    ["book-adventure", "Book Adventure"], ["rocketsfc", "Rockets FC"], ["preppr", "Preppr"],
  ],
  shipped: [
    ["browzr", "Browzr"], ["kickoff-hq", "KickoffHQ"], ["rovr", "Rovr"],
    ["preparingforai", "Preparing for AI"], ["rightcourtsc", "Right Court SC"],
  ],
} as const;

const VEHICLES: Array<{ id: VehicleId; name: string }> = [
  { id: "rover", name: "Land Rover" },
  { id: "vespa", name: "Vespa" },
  { id: "tractor", name: "Tractor" },
];

export interface HudState {
  stage: GarageStage;
  lightingMode: LightingMode;
  isBenchListOpen: boolean;
  hoveredStationId: StationId | null;
  selectedStationId: StationId | null;
  activeBuilding: BuildingId;
  activeVehicle: VehicleId;
  nearBuilding: BuildingId | null;
  isMuted: boolean;
  isTouchDevice: boolean;
  activeViewPreset: ViewPreset;
}

export interface HudCallbacks {
  onOpenDoor: () => void;
  onCloseDoor: () => void;
  onToggleLighting: () => void;
  onToggleBenchList: () => void;
  onSelectStation: (id: StationId) => void;
  onToggleMute: () => void;
  onPanView: (preset: ViewPreset) => void;
  onSwitchBuilding: (building: BuildingId) => void;
  onStartDriving: () => void;
  onStopDriving: (building?: BuildingId) => void;
  onSelectVehicle: (vehicle: VehicleId) => void;
  onHonkHorn: () => void;
  onDriveTouchInput: (control: "forward" | "backward" | "left" | "right" | "brake", pressed: boolean) => void;
}

export interface GarageHUDHandle {
  root: HTMLElement;
  update: (state: Partial<HudState>) => void;
  setDriveSpeed: (speed: number) => void;
  showToast: (message: string | null) => void;
  setHoverHint: (hint: string | null) => void;
  setProjectedLabels: (labels: ProjectedLabel[]) => void;
  closeAbout: () => void;
  isAboutOpen: () => boolean;
}

function keyHint(label: string): HTMLElement {
  return el("kbd", "key-hint", label);
}

function iconButton(
  iconName: IconName,
  label: string,
  onClick: () => void,
  hint?: string,
): HTMLButtonElement {
  const control = button("pill hud-button", "", onClick);
  control.append(icon(iconName), el("span", "desktop-label", label));
  if (hint) control.append(keyHint(hint));
  control.setAttribute("aria-label", label);
  return control;
}

export function createGarageHUD(callbacks: HudCallbacks): GarageHUDHandle {
  const state: HudState = {
    stage: "exterior",
    lightingMode: "night",
    isBenchListOpen: false,
    hoveredStationId: null,
    selectedStationId: null,
    activeBuilding: "jim",
    activeVehicle: "rover",
    nearBuilding: null,
    isMuted: false,
    isTouchDevice: false,
    activeViewPreset: "center",
  };
  const root = el("div", "hud");
  const header = el("header", "hud-header");
  const left = el("div", "hud-left");
  const badge = el("div", "pill building-badge");
  const badgeDot = el("span", "building-dot");
  const badgeName = el("strong", "", "JIM'S GARAGE");
  const badgeSuffix = el("span", "building-suffix", ".dev");
  badge.append(badgeDot, badgeName, badgeSuffix);
  left.append(badge);

  const switcher = el("div", "building-switcher");
  switcher.setAttribute("role", "group");
  switcher.setAttribute("aria-label", "Switch village stop");
  const switchButtons = new Map<BuildingId, HTMLButtonElement>();
  BUILDING_ORDER.forEach((building) => {
    const control = button("building-option", BUILDING_META[building].shortName, () => callbacks.onSwitchBuilding(building));
    switchButtons.set(building, control);
    switcher.append(control);
  });
  left.append(switcher);
  const driveToggle = button("drive-toggle", "", () => {
    if (state.stage === "driving") callbacks.onStopDriving();
    else callbacks.onStartDriving();
  });
  left.append(driveToggle);
  header.append(left);

  const nav = el("nav", "hud-nav");
  const aboutButton = iconButton("info", "About", () => setAboutOpen(!aboutOpen));
  const muteButton = iconButton("volume", "Sound", callbacks.onToggleMute, "M");
  const lightButton = iconButton("moon", "Light Switch", callbacks.onToggleLighting, "T");
  const doorButton = iconButton("door-open", "Open Garage", () => {
    if (state.stage === "interior" || state.stage === "inspecting") callbacks.onCloseDoor();
    else callbacks.onOpenDoor();
  });
  const benchButton = iconButton("grid", "Bench List", callbacks.onToggleBenchList, "L");
  nav.append(aboutButton, muteButton, lightButton, doorButton, benchButton);
  header.append(nav);
  root.append(header);

  const toast = el("div", "toast-pill");
  toast.setAttribute("role", "status");
  toast.setAttribute("aria-live", "polite");
  toast.hidden = true;
  root.append(toast);
  const hoverHint = el("div", "hover-hint");
  hoverHint.setAttribute("role", "status");
  hoverHint.hidden = true;
  root.append(hoverHint);

  let aboutOpen = false;
  const aboutBackdrop = button("about-backdrop", "Dismiss about popover", () => setAboutOpen(false));
  aboutBackdrop.hidden = true;
  const about = el("section", "about-popover");
  about.hidden = true;
  about.setAttribute("role", "dialog");
  about.setAttribute("aria-label", "About Jimmy Rhodes");
  const aboutClose = button("icon-button about-close", "Close about popover", () => setAboutOpen(false));
  aboutClose.replaceChildren(icon("x", 13));
  about.append(aboutClose);
  about.append(el("h2", "", "Jimmy Rhodes"));
  about.append(el("p", "about-kicker", "Builder & tinkerer · jimsgarage.dev"));
  about.append(el("p", "about-copy", "Home to shipped products like Browzr and KickoffHQ alongside live side builds and AI experiments."));
  const email = el("a", "contact-link", "jim@jimsgarage.dev");
  email.href = "mailto:jim@jimsgarage.dev";
  const github = el("a", "contact-link", "github.com/vincerhodes");
  github.href = "https://github.com/vincerhodes";
  github.target = "_blank";
  github.rel = "noopener noreferrer";
  about.append(email, github);
  about.append(button("about-bench-button", "Open Bench List", () => {
    setAboutOpen(false);
    callbacks.onToggleBenchList();
  }));
  root.append(aboutBackdrop, about);

  function setAboutOpen(open: boolean) {
    aboutOpen = open;
    about.hidden = !open;
    aboutBackdrop.hidden = !open;
    aboutButton.setAttribute("aria-pressed", String(open));
    aboutButton.classList.toggle("is-active", open);
  }

  const exterior = el("section", "exterior-bar");
  const exteriorCopy = el("p", "exterior-copy");
  const exteriorHelp = el("p", "exterior-help");
  const exteriorActions = el("div", "exterior-actions");
  const exteriorOpen = button("primary-action", "Open Garage", callbacks.onOpenDoor);
  const skipBench = button("text-action", "Skip to Bench List", callbacks.onToggleBenchList);
  const backJim = button("text-action", "← Back to Jim's Garage", () => callbacks.onSwitchBuilding("jim"));
  const exteriorDrive = button("secondary-action", "Drive Around (D)", callbacks.onStartDriving);
  exteriorDrive.prepend(icon("car", 13));
  exteriorActions.append(exteriorOpen, skipBench, backJim, exteriorDrive);
  exterior.append(exteriorCopy, exteriorHelp, exteriorActions);
  root.append(exterior);

  const interior = el("section", "interior-bar");
  const panTabs = el("div", "pan-tabs");
  panTabs.setAttribute("role", "tablist");
  const panButtons = new Map<ViewPreset, HTMLButtonElement>();
  ([["left", "Left Bench"], ["center", "Center"], ["right", "Shipped Wall"]] as const).forEach(([preset, label]) => {
    const control = button("pan-tab", label, () => callbacks.onPanView(preset));
    control.setAttribute("role", "tab");
    panButtons.set(preset, control);
    panTabs.append(control);
  });
  const dock = el("div", "station-dock");
  const interiorHelp = el("p", "interior-help");
  interior.append(panTabs, dock, interiorHelp);
  root.append(interior);
  let dockCategory: "experiment" | "shipped" = "experiment";
  let dockSignature = "";

  const driving = el("section", "driving-ui");
  const arrival = el("div", "arrival-banner");
  const arrivalText = el("span");
  const arrivalButton = button("primary-action", "Park & Visit (E)", () => {
    if (state.nearBuilding) callbacks.onStopDriving(state.nearBuilding);
  });
  arrival.append(arrivalText, arrivalButton);
  const driveBottom = el("div", "drive-bottom");
  const driveControls = el("div", "drive-controls");
  const vehicleGroup = el("div", "vehicle-group");
  vehicleGroup.setAttribute("role", "group");
  vehicleGroup.setAttribute("aria-label", "Select vehicle");
  const vehicleButtons = new Map<VehicleId, HTMLButtonElement>();
  VEHICLES.forEach((vehicle) => {
    const control = button("vehicle-option", vehicle.name, () => callbacks.onSelectVehicle(vehicle.id));
    vehicleButtons.set(vehicle.id, control);
    vehicleGroup.append(control);
  });
  const horn = button("horn-button", "Horn (Space)", callbacks.onHonkHorn);
  const speed = el("output", "speed-output", "0 km/h");
  speed.setAttribute("aria-label", "Current speed");
  const exitDrive = button("text-action", "Exit Drive Mode", () => callbacks.onStopDriving());
  driveControls.append(vehicleGroup, horn, speed, exitDrive);
  const driveHelp = el("p", "drive-help", "WASD / Arrows to drive · Space horn · E park at stop · Esc exit");
  driveBottom.append(driveControls, driveHelp);
  driving.append(arrival, driveBottom);
  root.append(driving);

  const touchLeft = el("div", "touch-steering");
  const touchRight = el("div", "touch-pedals");
  const touchButtons: HTMLButtonElement[] = [];
  function touchControl(
    parent: HTMLElement,
    control: "forward" | "backward" | "left" | "right" | "brake",
    label: string,
    className: string,
  ) {
    const item = button(`touch-control ${className}`, label);
    item.setAttribute("aria-label", label);
    const press = (event: PointerEvent) => {
      event.preventDefault();
      try { item.setPointerCapture(event.pointerId); } catch { /* Pointer may already be released. */ }
      callbacks.onDriveTouchInput(control, true);
    };
    const release = (event: PointerEvent) => {
      event.preventDefault();
      callbacks.onDriveTouchInput(control, false);
    };
    item.addEventListener("pointerdown", press);
    item.addEventListener("pointerup", release);
    item.addEventListener("pointercancel", release);
    parent.append(item);
    touchButtons.push(item);
  }
  touchControl(touchLeft, "left", "◀", "touch-round");
  touchControl(touchLeft, "right", "▶", "touch-round");
  touchControl(touchRight, "brake", "Brake", "touch-brake");
  const pedals = el("div", "pedal-stack");
  touchControl(pedals, "forward", "▲ Gas", "touch-gas");
  touchControl(pedals, "backward", "▼ Rev", "touch-reverse");
  touchRight.append(pedals);
  driving.append(touchLeft, touchRight);

  const projectedLabels = el("div", "projected-labels");
  root.append(projectedLabels);

  function syncDock() {
    const signature = [state.activeBuilding, dockCategory, state.hoveredStationId, state.selectedStationId].join(":");
    if (signature === dockSignature) return;
    dockSignature = signature;
    dock.replaceChildren();
    dock.className = `station-dock dock-${state.activeBuilding}`;
    if (state.activeBuilding === "jim") {
      const categories = el("div", "dock-categories");
      categories.setAttribute("role", "tablist");
      ([["experiment", "On the Bench (8)"], ["shipped", "Shipped Wall (5)"]] as const).forEach(([category, label]) => {
        const control = button("dock-category", label, () => {
          dockCategory = category;
          syncDock();
        });
        control.setAttribute("role", "tab");
        control.setAttribute("aria-selected", String(category === dockCategory));
        control.classList.toggle("is-active", category === dockCategory);
        categories.append(control);
      });
      dock.append(categories);
      const stations = el("div", "dock-stations");
      QUICK_DOCK[dockCategory].forEach(([id, name]) => {
        const active = id === state.hoveredStationId || id === state.selectedStationId;
        const control = button("station-pill", name, () => callbacks.onSelectStation(id));
        control.classList.toggle("is-active", active);
        control.setAttribute("aria-pressed", String(id === state.selectedStationId));
        stations.append(control);
      });
      dock.append(stations);
      return;
    }
    const stations = state.activeBuilding === "matt"
      ? FARM_STATIONS
      : state.activeBuilding === "sam" ? SAM_STATIONS : NORDY_STATIONS;
    stations.forEach((station) => {
      const active = station.id === state.hoveredStationId || station.id === state.selectedStationId;
      const name = station.id === "matt-descartwright" ? "Des Cartwright"
        : station.id === "matt-digitaldetox" ? "Digital Detox"
          : station.id === "sam-vietnam" ? "Vietnam Escape"
            : station.id === "nordy-patio" ? "Beer Garden Patio" : station.name;
      const control = button("station-pill", name, () => callbacks.onSelectStation(station.id));
      control.classList.toggle("is-active", active);
      control.setAttribute("aria-pressed", String(station.id === state.selectedStationId));
      dock.append(control);
    });
    if (state.activeBuilding === "matt") {
      dock.append(button("station-pill back-station", "← Back to Jim's Garage", () => callbacks.onSwitchBuilding("jim")));
    } else {
      dock.append(button("station-pill back-station", "← Drive / Switch", callbacks.onStartDriving));
    }
  }

  function sync() {
    const building = BUILDING_META[state.activeBuilding];
    const isDriving = state.stage === "driving";
    const isJim = state.activeBuilding === "jim";
    const doorIsOpen = state.stage === "interior" || state.stage === "inspecting";
    badgeName.textContent = isDriving ? "VILLAGE LOOP" : building.name;
    badgeSuffix.textContent = isDriving ? ".drive" : building.suffix;
    badge.className = `pill building-badge badge-${isDriving ? "driving" : state.activeBuilding}`;
    switchButtons.forEach((control, id) => {
      control.classList.toggle("is-active", id === state.activeBuilding);
      control.setAttribute("aria-pressed", String(id === state.activeBuilding));
    });
    driveToggle.replaceChildren(icon("car", 15), document.createTextNode(isDriving ? "Park" : "Drive"));
    if (!state.isTouchDevice && !isDriving) driveToggle.append(keyHint("D"));
    driveToggle.setAttribute("aria-label", isDriving ? "Park and exit drive mode" : "Drive (D)");
    muteButton.replaceChildren(icon(state.isMuted ? "volume-x" : "volume"), el("span", "desktop-label", state.isMuted ? "Muted" : "Sound"));
    if (!state.isTouchDevice) muteButton.append(keyHint("M"));
    muteButton.setAttribute("aria-pressed", String(state.isMuted));
    lightButton.replaceChildren(icon(state.lightingMode === "day" ? "sun" : "moon"), el("span", "desktop-label", "Light Switch"));
    if (!state.isTouchDevice) lightButton.append(keyHint("T"));
    const doorLabel = doorIsOpen
      ? `Close ${isJim ? "Door" : state.activeBuilding === "matt" ? "Barn" : state.activeBuilding === "sam" ? "Beach Hut" : "Hatch"}`
      : building.open;
    doorButton.replaceChildren(icon(doorIsOpen ? "door-closed" : "door-open"), el("span", "desktop-label", doorLabel));
    doorButton.hidden = isDriving;
    doorButton.setAttribute("aria-label", `${doorIsOpen ? "Close" : "Open"} ${building.noun} door`);
    benchButton.classList.toggle("is-active", state.isBenchListOpen);
    benchButton.setAttribute("aria-pressed", String(state.isBenchListOpen));

    exterior.hidden = state.stage !== "exterior";
    exteriorCopy.textContent = isJim
      ? "Jimmy Rhodes — builder of Browzr, KickoffHQ & 11 live experiments. Step inside."
      : state.activeBuilding === "matt"
        ? "Matt's Farm — upgraded from the potting shed. Click the tractor or swing open the barn doors."
        : state.activeBuilding === "sam"
          ? "Sam's Beach Hut — Vietnam coast vibes, Browzr HQ & warm sand."
          : "Nordy's Container Burger Bar — smash burgers, cold pints & south patio seating.";
    exteriorHelp.textContent = state.isTouchDevice
      ? isJim ? "Tap door to open · Swipe → for Matt's Farm" : "Tap to open · Use the village switcher to explore"
      : isJim ? "Click door or press Enter · Scroll or → for Matt's Farm next door · Press D to drive"
        : "Click to open or press Enter · Press D to drive";
    exteriorOpen.textContent = building.open;
    exteriorOpen.className = `primary-action action-${state.activeBuilding}`;
    skipBench.hidden = !isJim;
    backJim.hidden = state.activeBuilding !== "matt";

    interior.hidden = state.stage !== "interior";
    panTabs.hidden = !isJim;
    panButtons.forEach((control, preset) => {
      control.classList.toggle("is-active", state.activeViewPreset === preset);
      control.setAttribute("aria-selected", String(state.activeViewPreset === preset));
    });
    interiorHelp.textContent = isJim
      ? state.isTouchDevice ? "Tap any prop or plaque · Swipe to look around" : "Click any prop, plaque, or wall switch · Drag to look around"
      : state.activeBuilding === "matt"
        ? state.isTouchDevice ? "Tap any station, the barn bell, or the chicken · Swipe to look around" : "Click any station, the barn bell, or the chicken · Drag to look around"
        : state.isTouchDevice ? "Tap a station to take a closer look · Swipe to look around" : "Click a station to take a closer look · Drag to look around";
    syncDock();

    driving.hidden = !isDriving;
    arrival.hidden = !state.nearBuilding;
    if (state.nearBuilding) arrivalText.textContent = `Arrived at ${BUILDING_META[state.nearBuilding].displayName}`;
    arrival.classList.toggle("touch-arrival", state.isTouchDevice);
    vehicleButtons.forEach((control, id) => {
      control.classList.toggle("is-active", id === state.activeVehicle);
      control.setAttribute("aria-pressed", String(id === state.activeVehicle));
    });
    driveHelp.hidden = state.isTouchDevice;
    touchLeft.hidden = !state.isTouchDevice;
    touchRight.hidden = !state.isTouchDevice;
  }

  let toastTimeout: number | null = null;
  const showToast = (message: string | null) => {
    if (toastTimeout !== null) window.clearTimeout(toastTimeout);
    toast.hidden = !message;
    toast.textContent = message ?? "";
    if (message) toastTimeout = window.setTimeout(() => showToast(null), 3200);
  };
  let projectedSignature = "";
  const setProjectedLabels = (labels: ProjectedLabel[]) => {
    const visible = labels.filter((label) => label.visible && label.y > 90 && label.y < window.innerHeight - 175 && label.x > 44 && label.x < window.innerWidth - 44);
    const signature = visible.map((label) => `${label.id}:${Math.round(label.x)}:${Math.round(label.y)}`).join("|");
    if (signature === projectedSignature) return;
    projectedSignature = signature;
    projectedLabels.replaceChildren();
    visible.forEach((label) => {
      const item = state.isTouchDevice
        ? button("projected-label", label.name, () => callbacks.onSelectStation(label.id))
        : el("div", "projected-label", `${label.tag}  ${label.name}`);
      item.style.left = `${label.x}px`;
      item.style.top = `${label.y}px`;
      projectedLabels.append(item);
    });
  };
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && aboutOpen) setAboutOpen(false);
  });
  sync();
  return {
    root,
    update: (next) => {
      Object.assign(state, next);
      sync();
    },
    setDriveSpeed: (value) => { speed.textContent = `${Math.round(Math.abs(value))} km/h`; },
    showToast,
    setHoverHint: (hint) => {
      hoverHint.hidden = !hint;
      hoverHint.textContent = hint ?? "";
    },
    setProjectedLabels,
    closeAbout: () => setAboutOpen(false),
    isAboutOpen: () => aboutOpen,
  };
}
