import * as THREE from "three";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import {
  FARM_STATIONS,
  GARAGE_STATIONS,
  NORDY_STATIONS,
  SAM_STATIONS,
} from "./apps";
import { createWorkshopAudio } from "./garage/audio";
import { buildGarageRoom } from "./garage/scene/buildRoom";
import { buildProjectStations } from "./garage/scene/buildProps";
import { buildVillageWorld } from "./garage/scene/buildVillageWorld";
import { createLightingRig } from "./garage/scene/lighting";
import { createWorkshopTextures } from "./garage/scene/materials";
import { createVehicleController, type DriveInput } from "./garage/scene/vehicles";
import {
  BUILDING_ORDER,
  type BuildingId,
  CAMERA_POSES,
  type CameraPose,
  type EasterEggId,
  FARM_CAMERA_POSES,
  type FarmHandle,
  type GarageStage,
  type GarageStation,
  type LightingMode,
  NORDY_CAMERA_POSES,
  type PlotHandle,
  type ProjectedLabel,
  SAM_CAMERA_POSES,
  type StationHandle,
  type StationId,
  type VehicleId,
  type ViewPreset,
} from "./garage/types";
import { createBenchList } from "./ui/benchList";
import { el } from "./ui/dom";
import { createProjectDrawer } from "./ui/drawer";
import { createGarageHUD } from "./ui/hud";

declare global {
  interface Window {
    __jimsgarageWake?: () => void;
  }
}

const DOOR_STORAGE_KEY = "jimsgarage-door-open";
const DOOR_DURATION = 1100;
const CAMERA_DURATION = 1000;
const BUILDING_SWITCH_DURATION = 1050;
const JIM_STATIONS = GARAGE_STATIONS.filter(
  (station) => station.category === "experiment" || station.category === "shipped",
);
const EASTER_EGG_HINTS: Record<EasterEggId, string> = {
  wrench: "Spanner Wrench",
  vise: "Bench Vise",
  clock: "Workshop Clock",
  tractor: "Vintage Tractor",
  bell: "Barn Dinner Bell",
  chicken: "Barn Chicken",
  "old-shed": "Old Potting Shed",
  lantern: "Hội An Lantern",
  surfboard: "Surfboard",
  grill: "Smash Burger Grill",
  tap: "Beer Tap",
};

type MotionKind =
  | "door-open"
  | "door-close"
  | "inspect"
  | "return"
  | "building-switch"
  | "drive-start"
  | "drive-stop";

interface CameraMotion {
  kind: MotionKind;
  startedAt: number;
  duration: number;
  fromPosition: THREE.Vector3;
  fromTarget: THREE.Vector3;
  toPosition: THREE.Vector3;
  toTarget: THREE.Vector3;
  fromDoor: number;
  toDoor: number;
}

function easeInOutCubic(value: number) {
  return value < 0.5
    ? 4 * value * value * value
    : 1 - Math.pow(-2 * value + 2, 3) / 2;
}

function motionPose(pose: CameraPose) {
  return {
    position: new THREE.Vector3().fromArray(pose.position),
    target: new THREE.Vector3().fromArray(pose.target),
  };
}

function getAdaptiveFov(aspect: number) {
  return THREE.MathUtils.clamp(62 + (1.15 - aspect) * 18, 62, 74);
}

function getExteriorPose(aspect: number, fov: number): CameraPose {
  const tanHalfH = aspect * Math.tan(THREE.MathUtils.degToRad(fov / 2));
  const dz = Math.max(7.4, 4.75 / tanHalfH);
  return {
    position: [0, aspect < 0.85 ? 2.15 : 2.05, 4 + dz],
    target: [0, aspect < 0.85 ? 1.55 : 1.72, 4],
  };
}

function getInspectPose(
  station: GarageStation,
  aspect: number,
  isMobileWidth: boolean,
): CameraPose {
  if (!isMobileWidth && aspect >= 0.85) return station.inspectCamera;
  const target = new THREE.Vector3().fromArray(station.inspectCamera.target);
  const position = new THREE.Vector3()
    .fromArray(station.inspectCamera.position)
    .sub(target)
    .multiplyScalar(1.38)
    .add(target);
  target.y -= 0.48;
  position.y += 0.08;
  return {
    position: [position.x, position.y, position.z],
    target: [target.x, target.y, target.z],
  };
}

const app = document.getElementById("app");
if (!app) throw new Error("The static app entry point is missing.");

const appRoot: HTMLElement = app;

function showWebGLFallback() {
  const fallback = createBenchList(GARAGE_STATIONS, undefined, true);
  appRoot.replaceChildren(fallback.root);
  document.body.style.overflow = "auto";
}

let lastActivityAt = performance.now();
let renderDirty = true;
const markActive = () => {
  lastActivityAt = performance.now();
  renderDirty = true;
};
window.__jimsgarageWake = markActive;

const container = el("div", "garage-container");
app.append(container);
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(62, 1, 0.05, 160);
const currentTarget = new THREE.Vector3();
let renderer: THREE.WebGLRenderer;
let world: ReturnType<typeof buildVillageWorld>;
let vehicles: ReturnType<typeof createVehicleController>;
let room: ReturnType<typeof buildGarageRoom>;
let stationScene: ReturnType<typeof buildProjectStations>;
let textures: ReturnType<typeof createWorkshopTextures>;
let lighting: ReturnType<typeof createLightingRig>;
let pmremGenerator: THREE.PMREMGenerator | null = null;
let envRT: THREE.WebGLRenderTarget | null = null;
let farm: FarmHandle | null = null;
let samBeach: PlotHandle | null = null;
let nordyBar: PlotHandle | null = null;

try {
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("webgl2", {
    antialias: true,
    alpha: false,
    powerPreference: "high-performance",
  });
  if (!context) throw new Error("WebGL2 is unavailable.");
  renderer = new THREE.WebGLRenderer({ canvas, context, antialias: true, alpha: false });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 0.9;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.shadowMap.autoUpdate = false;
  renderer.shadowMap.needsUpdate = true;
  renderer.domElement.setAttribute(
    "aria-label",
    "Interactive drivable village with Jim's Garage, Matt's Farm, Sam's Beach, and Nordy's Bar",
  );
  container.prepend(renderer.domElement);

  pmremGenerator = new THREE.PMREMGenerator(renderer);
  const environmentScene = new RoomEnvironment();
  envRT = pmremGenerator.fromScene(environmentScene, 0.04);
  environmentScene.dispose();
  scene.environment = envRT.texture;
  scene.environmentIntensity = 0.18;

  textures = createWorkshopTextures(markActive);
  world = buildVillageWorld(scene, textures);
  vehicles = createVehicleController(scene);
  vehicles.setVisible(false);
  room = buildGarageRoom(scene, textures);
  stationScene = buildProjectStations(JIM_STATIONS, textures);
  scene.add(stationScene.root);
  lighting = createLightingRig(scene);
} catch {
  showWebGLFallback();
  throw new Error("Jim's Garage requires a browser with WebGL2 support.");
}

const audio = createWorkshopAudio();
let stage: GarageStage = "exterior";
let activeBuilding: BuildingId = "jim";
let lightingMode: LightingMode = "night";
let benchListOpen = false;
let isTouchDevice = false;
let activeViewPreset: ViewPreset = "center";
let activeVehicle: VehicleId = "rover";
let nearBuilding: BuildingId | null = null;
let selectedId: StationId | null = null;
let hoveredId: StationId | null = null;
let hoveredEasterEggId: EasterEggId | null = null;
let hoveredSwitch = false;
let hoveredDoor = false;
let motion: CameraMotion | null = null;
let doorProgress = 0;
let farmDoorProgress = 0;
let samDoorProgress = 0;
let nordyDoorProgress = 0;
let dayBlend = 0;
let lastAppliedDayBlend = -1;
let lastShadowUpdateAt = 0;
let shadowDirty = true;
let animationFrame = 0;
let lastRenderedAt = 0;
let lastDriveSpeedUpdate = -Infinity;
let lastTouchProjectionAt = -Infinity;
let lastProjectedLabelSignature = "";
let lastTouchProjectedLabelSignature = "";
let driveStarting = false;
const plotPromises = new Map<BuildingId, Promise<PlotHandle | FarmHandle>>();

const stationConfigs = new Map(GARAGE_STATIONS.map((station) => [station.id, station]));
const stationHandles = new Map<StationId, StationHandle>(stationScene.handles);
const stationMeshes: Record<BuildingId, THREE.Object3D[]> = {
  jim: Array.from(stationScene.handles.values()).flatMap((handle) => handle.hitMeshes),
  matt: [],
  sam: [],
  nordy: [],
};
const buildingStations: Record<BuildingId, GarageStation[]> = {
  jim: JIM_STATIONS,
  matt: FARM_STATIONS,
  sam: SAM_STATIONS,
  nordy: NORDY_STATIONS,
};
const driveInput: DriveInput = { forward: false, backward: false, left: false, right: false, brake: false };
const idleDriveInput: DriveInput = { forward: false, backward: false, left: false, right: false, brake: false };
const raycaster = new THREE.Raycaster();
const pointerNdc = new THREE.Vector2();
const pointerGoal = new THREE.Vector2();
const pointerCurrent = new THREE.Vector2();
const lookGoal = new THREE.Vector2();
const lookCurrent = new THREE.Vector2();
const desiredPosition = new THREE.Vector3();
const desiredTarget = new THREE.Vector3();
const projectedAnchor = new THREE.Vector3();

const getPlot = (building: BuildingId): PlotHandle | FarmHandle | null => {
  if (building === "matt") return farm;
  if (building === "sam") return samBeach;
  if (building === "nordy") return nordyBar;
  return null;
};

function getBuildingPose(building: BuildingId, interior = false): CameraPose {
  if (building === "matt") return interior ? FARM_CAMERA_POSES.interior : FARM_CAMERA_POSES.exterior;
  if (building === "sam") return interior ? SAM_CAMERA_POSES.interior : SAM_CAMERA_POSES.exterior;
  if (building === "nordy") return interior ? NORDY_CAMERA_POSES.interior : NORDY_CAMERA_POSES.exterior;
  return interior ? CAMERA_POSES.interior : getExteriorPose(camera.aspect, camera.fov);
}

function getDoorProgress(building: BuildingId) {
  if (building === "matt") return farmDoorProgress;
  if (building === "sam") return samDoorProgress;
  if (building === "nordy") return nordyDoorProgress;
  return doorProgress;
}

function setDoorProgress(building: BuildingId, progress: number) {
  const previous = getDoorProgress(building);
  if (Math.abs(progress - previous) > 0.001) shadowDirty = true;
  if (building === "matt") farmDoorProgress = progress;
  else if (building === "sam") samDoorProgress = progress;
  else if (building === "nordy") nordyDoorProgress = progress;
  else doorProgress = progress;
  getPlot(building)?.setDoorProgress(progress);
  if (building === "jim") room.setDoorProgress(progress);
}

function closeAllDoors() {
  BUILDING_ORDER.forEach((building) => setDoorProgress(building, 0));
}

function clearDriveInput() {
  (Object.keys(driveInput) as Array<keyof DriveInput>).forEach((control) => {
    driveInput[control] = false;
  });
}

function updateCursor() {
  if (dragging) renderer.domElement.style.cursor = "grabbing";
  else if (hoveredId || hoveredEasterEggId || hoveredSwitch || hoveredDoor) renderer.domElement.style.cursor = "pointer";
  else if (stage === "interior") renderer.domElement.style.cursor = pointerDown ? "grabbing" : "grab";
  else renderer.domElement.style.cursor = "default";
}

function clearHover() {
  if (hoveredId) stationHandles.get(hoveredId)?.setHovered(false);
  hoveredId = null;
  hoveredEasterEggId = null;
  hoveredSwitch = false;
  hoveredDoor = false;
  room.setDoorHovered(false);
  room.setSwitchHovered(false);
  farm?.setDoorHovered(false);
  samBeach?.setDoorHovered(false);
  nordyBar?.setDoorHovered(false);
  hud.setHoverHint(null);
  hud.setProjectedLabels([]);
  lastProjectedLabelSignature = "";
  lastTouchProjectedLabelSignature = "";
  hud.update({ hoveredStationId: null });
  updateCursor();
}

function setHoveredStation(id: StationId | null) {
  if (hoveredId === id) return;
  if (hoveredId) stationHandles.get(hoveredId)?.setHovered(false);
  hoveredId = id;
  if (id) {
    stationHandles.get(id)?.setHovered(true);
    audio.playHover();
  }
  if (!id && !isTouchDevice) {
    hud.setProjectedLabels([]);
    lastProjectedLabelSignature = "";
  }
  hud.update({ hoveredStationId: id });
  updateCursor();
}

function clearSelection() {
  if (selectedId) stationHandles.get(selectedId)?.setSelected(false);
  selectedId = null;
  drawer.close();
  hud.update({ selectedStationId: null });
}

function resetLook() {
  pointerGoal.set(0, 0);
  lookGoal.set(0, 0);
}

function panToViewPreset(preset: ViewPreset) {
  markActive();
  if (preset === "left") lookGoal.set(-0.92, 0);
  else if (preset === "right") lookGoal.set(0.92, 0.04);
  else lookGoal.set(0, 0);
}

function updateActiveViewPreset() {
  const next = lookGoal.x < -0.45 ? "left" : lookGoal.x > 0.45 ? "right" : "center";
  if (next !== activeViewPreset) {
    activeViewPreset = next;
    hud.update({ activeViewPreset: next });
  }
}

function changeStage(next: GarageStage) {
  stage = next;
  hud.update({ stage: next });
}

function beginMotion(
  kind: MotionKind,
  pose: CameraPose,
  duration: number,
  toDoor = getDoorProgress(activeBuilding),
) {
  const destination = motionPose(pose);
  motion = {
    kind,
    startedAt: performance.now(),
    duration,
    fromPosition: camera.position.clone(),
    fromTarget: currentTarget.clone(),
    toPosition: destination.position,
    toTarget: destination.target,
    fromDoor: getDoorProgress(activeBuilding),
    toDoor,
  };
  markActive();
}

function playDoorAudio(building: BuildingId, opening: boolean) {
  if (building === "matt") audio.playBarnDoor(opening);
  else if (building === "sam") audio.playBeachHutDoor(opening);
  else if (building === "nordy") audio.playBarHatch(opening);
  else audio.playDoor(opening);
}

async function loadPlot(building: BuildingId, notify = false): Promise<PlotHandle | FarmHandle | null> {
  if (building === "jim") return null;
  const loaded = getPlot(building);
  if (loaded) return loaded;
  const pending = plotPromises.get(building);
  if (pending) {
    if (notify) hud.showToast("Loading plot...");
    const plot = await pending;
    if (notify) hud.showToast(null);
    return plot;
  }
  if (notify) hud.showToast("Loading plot...");
  const promise = (async (): Promise<PlotHandle | FarmHandle> => {
    let plot: PlotHandle | FarmHandle;
    if (building === "matt") {
      const { buildMattsFarm } = await import("./garage/scene/buildMattsFarm");
      farm = buildMattsFarm(scene, FARM_STATIONS, textures);
      plot = farm;
    } else if (building === "sam") {
      const { buildSamsBeach } = await import("./garage/scene/buildSamsBeach");
      samBeach = buildSamsBeach(scene, SAM_STATIONS, textures);
      plot = samBeach;
    } else {
      const { buildNordysBar } = await import("./garage/scene/buildNordysBar");
      nordyBar = buildNordysBar(scene, NORDY_STATIONS, textures);
      plot = nordyBar;
    }
    plot.handles.forEach((handle, id) => stationHandles.set(id, handle));
    stationMeshes[building] = Array.from(plot.handles.values()).flatMap((handle) => handle.hitMeshes);
    plot.setDoorProgress(getDoorProgress(building));
    plot.setLightingMode("day", dayBlend);
    plot.group.visible = !(stage === "interior" && activeBuilding === "jim");
    shadowDirty = true;
    markActive();
    return plot;
  })();
  plotPromises.set(building, promise);
  try {
    const plot = await promise;
    if (notify) hud.showToast(null);
    return plot;
  } catch (error) {
    plotPromises.delete(building);
    hud.showToast("That plot could not load. Please try again.");
    throw error;
  }
}

async function switchBuilding(target: BuildingId) {
  markActive();
  shadowDirty = true;
  if (stage === "driving") {
    await stopDriving(target);
    return;
  }
  if (target === activeBuilding && stage === "exterior") return;
  await loadPlot(target, true);
  clearHover();
  clearSelection();
  resetLook();
  pointerCurrent.set(0, 0);
  lookCurrent.set(0, 0);
  closeAllDoors();
  activeBuilding = target;
  hud.update({ activeBuilding: target });
  changeStage("opening");
  try { window.sessionStorage.removeItem(DOOR_STORAGE_KEY); } catch { /* Storage is optional. */ }
  beginMotion("building-switch", getBuildingPose(target), BUILDING_SWITCH_DURATION, 0);
}

function startDoorMotion(open: boolean) {
  clearHover();
  clearSelection();
  resetLook();
  playDoorAudio(activeBuilding, open);
  changeStage("opening");
  beginMotion(
    open ? "door-open" : "door-close",
    getBuildingPose(activeBuilding, open),
    DOOR_DURATION,
    open ? 1 : 0,
  );
}

async function openGarage() {
  markActive();
  shadowDirty = true;
  if (stage !== "exterior" && !(stage === "opening" && motion?.kind === "door-close")) return;
  await loadPlot(activeBuilding, true);
  startDoorMotion(true);
}

function closeGarage() {
  markActive();
  shadowDirty = true;
  if (
    stage === "interior" || stage === "inspecting"
    || (stage === "opening" && motion?.kind === "door-open")
  ) startDoorMotion(false);
}

function toggleGarageLighting() {
  markActive();
  shadowDirty = true;
  lightingMode = lightingMode === "night" ? "day" : "night";
  hud.update({ lightingMode });
  audio.playLightSwitch(lightingMode === "day");
}

function toggleMute() {
  markActive();
  audio.setMuted(!audio.isMuted());
  hud.update({ isMuted: audio.isMuted() });
}

function inspectStation(id: StationId) {
  markActive();
  if (stage !== "interior") return;
  const station = stationConfigs.get(id);
  if (!station) return;
  clearHover();
  clearSelection();
  resetLook();
  selectedId = id;
  stationHandles.get(id)?.setSelected(true);
  hud.update({ selectedStationId: id });
  drawer.show(station);
  audio.playSelect();
  changeStage("inspecting");
  beginMotion("inspect", getInspectPose(station, camera.aspect, window.innerWidth < 768), CAMERA_DURATION);
}

function stepBack() {
  markActive();
  if (stage !== "inspecting" || motion?.kind === "return") return;
  clearSelection();
  resetLook();
  beginMotion("return", getBuildingPose(activeBuilding, true), CAMERA_DURATION);
}

async function startDriving() {
  markActive();
  if (stage === "driving" || driveStarting) return;
  driveStarting = true;
  try {
    await Promise.all((["matt", "sam", "nordy"] as BuildingId[]).map((building) => loadPlot(building, true)));
    shadowDirty = true;
    clearHover();
    clearSelection();
    resetLook();
    closeAllDoors();
    clearDriveInput();
    setBenchListOpen(false);
    try { window.sessionStorage.removeItem(DOOR_STORAGE_KEY); } catch { /* Storage is optional. */ }
    vehicles.placeAtBuilding(activeBuilding);
    vehicles.setVisible(true);
    activeVehicle = vehicles.getVehicle();
    nearBuilding = activeBuilding;
    lastDriveSpeedUpdate = -Infinity;
    hud.setDriveSpeed(0);
    hud.update({ activeVehicle, nearBuilding });
    changeStage("driving");
    vehicles.getChaseCamera(desiredPosition, desiredTarget);
    beginMotion("drive-start", {
      position: desiredPosition.toArray() as [number, number, number],
      target: desiredTarget.toArray() as [number, number, number],
    }, 700, 0);
  } finally {
    driveStarting = false;
  }
}

async function stopDriving(targetBuilding?: BuildingId) {
  markActive();
  if (stage !== "driving") return;
  const target = targetBuilding ?? nearBuilding ?? activeBuilding;
  await loadPlot(target, true);
  shadowDirty = true;
  clearDriveInput();
  clearHover();
  clearSelection();
  resetLook();
  vehicles.setVisible(false);
  nearBuilding = null;
  activeBuilding = target;
  hud.setDriveSpeed(0);
  hud.update({ nearBuilding, activeBuilding });
  changeStage("opening");
  beginMotion("drive-stop", getBuildingPose(target), BUILDING_SWITCH_DURATION, 0);
}

function honkHorn() {
  markActive();
  if (stage !== "driving") return;
  vehicles.triggerHornEffect();
  audio.playHorn(vehicles.getVehicle());
}

function setBenchListOpen(open: boolean) {
  markActive();
  benchListOpen = open;
  benchList.setOpen(open);
  hud.update({ isBenchListOpen: open });
}

const hud = createGarageHUD({
  onOpenDoor: () => void openGarage(),
  onCloseDoor: closeGarage,
  onToggleLighting: toggleGarageLighting,
  onToggleBenchList: () => setBenchListOpen(!benchListOpen),
  onSelectStation: inspectStation,
  onToggleMute: toggleMute,
  onPanView: panToViewPreset,
  onSwitchBuilding: (building) => void switchBuilding(building),
  onStartDriving: () => void startDriving(),
  onStopDriving: (building) => void stopDriving(building),
  onSelectVehicle: (vehicle) => {
    markActive();
    vehicles.setVehicle(vehicle);
    activeVehicle = vehicle;
    hud.update({ activeVehicle });
  },
  onHonkHorn: honkHorn,
  onDriveTouchInput: (control, pressed) => {
    markActive();
    driveInput[control] = pressed;
  },
});
const drawer = createProjectDrawer(stepBack);
const benchList = createBenchList(GARAGE_STATIONS, () => setBenchListOpen(false));
container.append(hud.root, drawer.root, benchList.root);

function updateTouchDevice() {
  const next = window.matchMedia("(pointer: coarse)").matches
    || (navigator.maxTouchPoints > 0 && window.innerWidth < 1024);
  if (next !== isTouchDevice) {
    isTouchDevice = next;
    hud.update({ isTouchDevice: next });
  }
}
updateTouchDevice();

function stepBuilding(direction: -1 | 1) {
  const index = BUILDING_ORDER.indexOf(activeBuilding);
  const next = BUILDING_ORDER[index + direction];
  if (next) void switchBuilding(next);
}

let pointerDown = false;
let dragPointerId: number | null = null;
let dragStartX = 0;
let dragStartY = 0;
let dragLastX = 0;
let dragLastY = 0;
let dragDistance = 0;
let dragging = false;
let exteriorSwipePointerId: number | null = null;
let exteriorSwipeStartX = 0;
let exteriorSwipeStartY = 0;

function resize() {
  markActive();
  shadowDirty = true;
  updateTouchDevice();
  const width = Math.max(container.clientWidth, 1);
  const height = Math.max(container.clientHeight, 1);
  camera.aspect = width / height;
  camera.fov = getAdaptiveFov(camera.aspect);
  camera.updateProjectionMatrix();
  const yawLimit = camera.aspect < 0.9 ? 1.08 : 0.55;
  lookGoal.x = THREE.MathUtils.clamp(lookGoal.x, -yawLimit, yawLimit);
  if ((stage === "exterior" || stage === "interior") && motion === null) {
    const pose = getBuildingPose(activeBuilding, stage === "interior");
    camera.position.fromArray(pose.position);
    currentTarget.fromArray(pose.target);
    camera.lookAt(currentTarget);
  }
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));
  renderer.setSize(width, height, false);
}

function raycastFromEvent(event: PointerEvent) {
  const bounds = renderer.domElement.getBoundingClientRect();
  pointerNdc.set(
    ((event.clientX - bounds.left) / bounds.width) * 2 - 1,
    -((event.clientY - bounds.top) / bounds.height) * 2 + 1,
  );
  raycaster.setFromCamera(pointerNdc, camera);
}

function onPointerDown(event: PointerEvent) {
  markActive();
  if (event.button !== 0) return;
  if (stage === "exterior") {
    if (event.pointerType === "touch" && exteriorSwipePointerId === null) {
      exteriorSwipePointerId = event.pointerId;
      exteriorSwipeStartX = event.clientX;
      exteriorSwipeStartY = event.clientY;
      try { renderer.domElement.setPointerCapture(event.pointerId); } catch { /* Capture is optional. */ }
    }
    return;
  }
  if (stage !== "interior") return;
  pointerDown = true;
  dragPointerId = event.pointerId;
  dragStartX = dragLastX = event.clientX;
  dragStartY = dragLastY = event.clientY;
  dragDistance = 0;
  dragging = false;
  pointerGoal.set(0, 0);
  try { renderer.domElement.setPointerCapture(event.pointerId); } catch { /* Capture is optional. */ }
  updateCursor();
}

function onPointerMove(event: PointerEvent) {
  markActive();
  raycastFromEvent(event);
  if (!pointerDown) pointerGoal.copy(pointerNdc);
  if (pointerDown && event.pointerId === dragPointerId) {
    const dx = event.clientX - dragLastX;
    const dy = event.clientY - dragLastY;
    dragLastX = event.clientX;
    dragLastY = event.clientY;
    dragDistance = Math.hypot(event.clientX - dragStartX, event.clientY - dragStartY);
    if (dragDistance > 6) {
      if (!dragging) {
        dragging = true;
        clearHover();
      }
      const yawLimit = camera.aspect < 0.9 ? 1.08 : 0.55;
      const sensitivity = isTouchDevice ? 0.0055 : 0.004;
      lookGoal.x = THREE.MathUtils.clamp(lookGoal.x - dx * sensitivity, -yawLimit, yawLimit);
      lookGoal.y = THREE.MathUtils.clamp(lookGoal.y - dy * 0.003, -0.18, 0.18);
      updateCursor();
      return;
    }
  }
  if (
    event.pointerId === exteriorSwipePointerId
    && Math.hypot(event.clientX - exteriorSwipeStartX, event.clientY - exteriorSwipeStartY) > 6
  ) {
    if (hoveredDoor) clearHover();
    return;
  }
  if (stage === "exterior") {
    const plot = getPlot(activeBuilding);
    const hit = raycaster.intersectObjects(plot?.exteriorEasterEggHitMeshes ?? [], false)[0];
    const eggId = hit?.object.userData.easterEggId as EasterEggId | undefined;
    if (eggId) {
      if (hoveredEasterEggId !== eggId) audio.playHover();
      hoveredEasterEggId = eggId;
      hoveredDoor = false;
      room.setDoorHovered(false);
      farm?.setDoorHovered(false);
      samBeach?.setDoorHovered(false);
      nordyBar?.setDoorHovered(false);
      hud.setHoverHint(EASTER_EGG_HINTS[eggId]);
      updateCursor();
      return;
    }
    hoveredEasterEggId = null;
    hud.setHoverHint(null);
    const overDoor = raycaster.intersectObjects(plot?.doorHitMeshes ?? room.doorHitMeshes, false).length > 0;
    if (overDoor && !hoveredDoor) audio.playHover();
    hoveredDoor = overDoor;
    room.setDoorHovered(overDoor && activeBuilding === "jim");
    farm?.setDoorHovered(overDoor && activeBuilding === "matt");
    samBeach?.setDoorHovered(overDoor && activeBuilding === "sam");
    nordyBar?.setDoorHovered(overDoor && activeBuilding === "nordy");
    updateCursor();
    return;
  }
  if (stage !== "interior") return;
  const plot = getPlot(activeBuilding);
  const overSwitch = activeBuilding === "jim"
    && raycaster.intersectObjects(room.switchHitMeshes, false).length > 0;
  if (overSwitch) {
    setHoveredStation(null);
    hoveredEasterEggId = null;
    if (!hoveredSwitch) audio.playHover();
    hoveredSwitch = true;
    room.setSwitchHovered(true);
    hud.setHoverHint("Light Switch (T)");
    updateCursor();
    return;
  }
  hoveredSwitch = false;
  room.setSwitchHovered(false);
  const eggHit = raycaster.intersectObjects(
    plot?.interiorEasterEggHitMeshes ?? room.easterEggHitMeshes,
    false,
  )[0];
  const eggId = eggHit?.object.userData.easterEggId as EasterEggId | undefined;
  if (eggId) {
    setHoveredStation(null);
    if (hoveredEasterEggId !== eggId) audio.playHover();
    hoveredEasterEggId = eggId;
    hud.setHoverHint(EASTER_EGG_HINTS[eggId]);
    updateCursor();
    return;
  }
  hoveredEasterEggId = null;
  const stationHit = raycaster.intersectObjects(stationMeshes[activeBuilding], false)[0];
  const id = stationHit?.object.userData.stationId as StationId | undefined;
  setHoveredStation(id ?? null);
  hud.setHoverHint(null);
  updateCursor();
}

function onPointerUp(event: PointerEvent) {
  markActive();
  const wasExteriorSwipe = event.pointerId === exteriorSwipePointerId;
  if (wasExteriorSwipe) {
    const dx = event.clientX - exteriorSwipeStartX;
    const dy = event.clientY - exteriorSwipeStartY;
    exteriorSwipePointerId = null;
    try { renderer.domElement.releasePointerCapture(event.pointerId); } catch { /* Already released. */ }
    if (Math.abs(dx) > 55 && Math.abs(dx) > Math.abs(dy) * 1.3) {
      if (stage === "exterior" && motion === null) stepBuilding(dx < 0 ? 1 : -1);
      dragDistance = 0;
      updateCursor();
      return;
    }
  }
  const wasInteriorDrag = pointerDown && event.pointerId === dragPointerId;
  const suppressSelection = wasInteriorDrag && dragDistance > 6;
  if (wasInteriorDrag) {
    pointerDown = false;
    dragPointerId = null;
    dragging = false;
    try { renderer.domElement.releasePointerCapture(event.pointerId); } catch { /* Already released. */ }
  }
  raycastFromEvent(event);
  if (!suppressSelection) {
    const plot = getPlot(activeBuilding);
    if (stage === "exterior") {
      const eggHit = raycaster.intersectObjects(plot?.exteriorEasterEggHitMeshes ?? [], false)[0];
      const eggId = eggHit?.object.userData.easterEggId as EasterEggId | undefined;
      if (eggId && plot) {
        shadowDirty = true;
        const message = plot.triggerEasterEgg(eggId);
        audio.playEasterEgg(eggId);
        if (message) hud.showToast(message);
      } else if (raycaster.intersectObjects(plot?.doorHitMeshes ?? room.doorHitMeshes, false).length > 0) {
        void openGarage();
      }
    } else if (stage === "interior") {
      if (activeBuilding === "jim" && raycaster.intersectObjects(room.switchHitMeshes, false).length > 0) {
        toggleGarageLighting();
      } else {
        const eggHit = raycaster.intersectObjects(
          plot?.interiorEasterEggHitMeshes ?? room.easterEggHitMeshes,
          false,
        )[0];
        const eggId = eggHit?.object.userData.easterEggId as EasterEggId | undefined;
        if (eggId) {
          shadowDirty = true;
          const message = plot ? plot.triggerEasterEgg(eggId) : room.triggerEasterEgg(eggId);
          audio.playEasterEgg(eggId);
          if (message) hud.showToast(message);
        } else {
          const stationHit = raycaster.intersectObjects(stationMeshes[activeBuilding], false)[0];
          const id = stationHit?.object.userData.stationId as StationId | undefined;
          if (id) inspectStation(id);
        }
      }
    } else if (stage === "inspecting") {
      stepBack();
    }
  }
  dragDistance = 0;
  updateCursor();
}

function endPointerDrag() {
  pointerDown = false;
  dragPointerId = null;
  exteriorSwipePointerId = null;
  dragDistance = 0;
  dragging = false;
  pointerGoal.set(0, 0);
  clearDriveInput();
  clearHover();
}

function onPointerLeave() {
  pointerGoal.set(0, 0);
  if (!pointerDown) clearHover();
}

function onWheel(event: WheelEvent) {
  markActive();
  if (stage !== "exterior" || motion !== null) return;
  if (Math.abs(event.deltaX) > Math.abs(event.deltaY) && Math.abs(event.deltaX) > 12) {
    event.preventDefault();
    stepBuilding(event.deltaX > 0 ? 1 : -1);
    return;
  }
  if (event.deltaY > 25 && activeBuilding === "jim") {
    event.preventDefault();
    void openGarage();
  }
}

function getDriveControl(key: string): keyof DriveInput | null {
  if (key === "w" || key === "arrowup") return "forward";
  if (key === "s" || key === "arrowdown") return "backward";
  if (key === "a" || key === "arrowleft") return "left";
  if (key === "d" || key === "arrowright") return "right";
  return null;
}

function onKeyDown(event: KeyboardEvent) {
  markActive();
  if (event.key === "Escape") {
    if (stage === "driving") void stopDriving();
    else if (benchListOpen) setBenchListOpen(false);
    else if (hud.isAboutOpen()) hud.closeAbout();
    else stepBack();
    return;
  }
  const target = event.target as HTMLElement | null;
  if (target?.isContentEditable || target?.tagName === "INPUT" || target?.tagName === "TEXTAREA" || target?.tagName === "SELECT") return;
  const key = event.key.toLowerCase();
  if (stage === "driving") {
    const control = getDriveControl(key);
    if (control) {
      event.preventDefault();
      driveInput[control] = true;
      return;
    }
    if (key === " ") {
      event.preventDefault();
      if (!event.repeat) honkHorn();
      return;
    }
    if (key === "e") {
      event.preventDefault();
      if (!event.repeat && nearBuilding) void stopDriving(nearBuilding);
      return;
    }
  } else if (key === "d") {
    event.preventDefault();
    if (!event.repeat) void startDriving();
    return;
  }
  if (key === "m") {
    if (!event.repeat) toggleMute();
    return;
  }
  if (key === "l") {
    if (!event.repeat) setBenchListOpen(!benchListOpen);
    return;
  }
  if (key === "t") {
    if (!event.repeat) toggleGarageLighting();
    return;
  }
  if (stage === "exterior" && (event.key === "ArrowRight" || event.key === "ArrowLeft")) {
    event.preventDefault();
    if (!event.repeat && motion === null) stepBuilding(event.key === "ArrowRight" ? 1 : -1);
    return;
  }
  if (stage === "exterior" && (event.key === "Enter" || event.key === " ")) {
    event.preventDefault();
    if (!event.repeat) void openGarage();
  }
}

function onKeyUp(event: KeyboardEvent) {
  markActive();
  const control = getDriveControl(event.key.toLowerCase());
  if (control) {
    driveInput[control] = false;
    if (stage === "driving") event.preventDefault();
  }
}

function updateProjectedLabels(now: number) {
  if (isTouchDevice && stage === "interior") {
    if (now - lastTouchProjectionAt < 1000 / 15) return;
    lastTouchProjectionAt = now;
    const labels: ProjectedLabel[] = [];
    buildingStations[activeBuilding].forEach((station) => {
      const handle = stationHandles.get(station.id);
      if (!handle) return;
      handle.group.getWorldPosition(projectedAnchor);
      projectedAnchor.project(camera);
      labels.push({
        id: station.id,
        name: station.name,
        tag: station.tag,
        category: station.category,
        x: (projectedAnchor.x * 0.5 + 0.5) * container.clientWidth,
        y: (-projectedAnchor.y * 0.5 + 0.5) * container.clientHeight,
        visible: projectedAnchor.z >= -1 && projectedAnchor.z <= 1
          && Math.abs(projectedAnchor.x) <= 1 && Math.abs(projectedAnchor.y) <= 1,
      });
    });
    const signature = labels.map((label) => `${label.id}:${label.visible}:${Math.round(label.x)}:${Math.round(label.y)}`).join("|");
    if (signature !== lastTouchProjectedLabelSignature) {
      lastTouchProjectedLabelSignature = signature;
      hud.setProjectedLabels(labels);
    }
    return;
  }
  if (lastTouchProjectedLabelSignature) {
    lastTouchProjectedLabelSignature = "";
    hud.setProjectedLabels([]);
  }
  if (!isTouchDevice && hoveredId && stage === "interior") {
    const station = stationConfigs.get(hoveredId);
    const handle = stationHandles.get(hoveredId);
    if (!station || !handle) return;
    handle.group.getWorldPosition(projectedAnchor);
    projectedAnchor.project(camera);
    const label: ProjectedLabel = {
      id: station.id,
      name: station.name,
      tag: station.tag,
      category: station.category,
      x: (projectedAnchor.x * 0.5 + 0.5) * container.clientWidth,
      y: (-projectedAnchor.y * 0.5 + 0.5) * container.clientHeight,
      visible: projectedAnchor.z >= -1 && projectedAnchor.z <= 1
        && Math.abs(projectedAnchor.x) <= 1 && Math.abs(projectedAnchor.y) <= 1,
    };
    const signature = `${label.id}:${label.visible}:${Math.round(label.x * 4)}:${Math.round(label.y * 4)}`;
    if (signature !== lastProjectedLabelSignature) {
      lastProjectedLabelSignature = signature;
      hud.setProjectedLabels([label]);
    }
  }
}

function animate(now: number) {
  animationFrame = window.requestAnimationFrame(animate);
  if (document.hidden) return;
  const targetBlend = lightingMode === "day" ? 1 : 0;
  const isDriving = stage === "driving";
  const animating = isDriving || stage === "opening" || motion !== null
    || Math.abs(dayBlend - targetBlend) > 0.001;
  const idleFor = now - lastActivityAt;
  if (!animating && !renderDirty && idleFor > 5000) return;
  const frameInterval = animating || idleFor < 2500 ? 0 : 66;
  if (now - lastRenderedAt < frameInterval) return;
  const dt = Math.min(lastRenderedAt ? (now - lastRenderedAt) / 1000 : 1 / 60, 0.08);
  lastRenderedAt = now;
  renderDirty = false;
  const elapsed = now / 1000;
  const driveState = vehicles.update(
    elapsed,
    dt,
    isDriving ? driveInput : idleDriveInput,
    world.obstacles,
    world.worldBounds,
  );
  if (isDriving) {
    if (driveState.speed > 0.2 && now - lastShadowUpdateAt >= 120) shadowDirty = true;
    if (nearBuilding !== driveState.nearBuilding) {
      nearBuilding = driveState.nearBuilding;
      hud.update({ nearBuilding });
    }
    if (now - lastDriveSpeedUpdate >= 125) {
      lastDriveSpeedUpdate = now;
      hud.setDriveSpeed(driveState.speed * 3.6);
    }
  }

  if (motion) {
    const progress = THREE.MathUtils.clamp((now - motion.startedAt) / motion.duration, 0, 1);
    const eased = easeInOutCubic(progress);
    camera.position.lerpVectors(motion.fromPosition, motion.toPosition, eased);
    currentTarget.lerpVectors(motion.fromTarget, motion.toTarget, eased);
    if (motion.kind === "door-open" || motion.kind === "door-close") {
      setDoorProgress(activeBuilding, THREE.MathUtils.lerp(motion.fromDoor, motion.toDoor, eased));
    }
    if (progress === 1) {
      const completed = motion.kind;
      motion = null;
      if (completed === "door-open") {
        changeStage("interior");
        if (activeBuilding === "jim") {
          try { window.sessionStorage.setItem(DOOR_STORAGE_KEY, "1"); } catch { /* Storage is optional. */ }
        }
      } else if (completed === "door-close") {
        changeStage("exterior");
        try { window.sessionStorage.removeItem(DOOR_STORAGE_KEY); } catch { /* Storage is optional. */ }
      } else if (completed === "return") {
        changeStage("interior");
      } else if (completed === "building-switch" || completed === "drive-stop") {
        changeStage("exterior");
      }
    }
  } else if (isDriving) {
    vehicles.getChaseCamera(desiredPosition, desiredTarget);
    const damping = 1 - Math.exp(-6.5 * dt);
    camera.position.lerp(desiredPosition, damping);
    currentTarget.lerp(desiredTarget, damping);
  } else if (stage === "interior") {
    const damping = 1 - Math.exp(-7 * dt);
    pointerCurrent.lerp(pointerGoal, damping);
    lookCurrent.lerp(lookGoal, damping);
    const interiorPose = getBuildingPose(activeBuilding, true);
    const lookDistance = activeBuilding === "jim" ? 6.35 : 4.55;
    const yawLimit = camera.aspect < 0.9 ? 1.08 : 0.55;
    const baseYaw = activeBuilding === "jim" && camera.aspect < 0.9
      ? 0
      : Math.atan2(
          interiorPose.target[0] - interiorPose.position[0],
          interiorPose.position[2] - interiorPose.target[2],
        );
    const yaw = baseYaw + THREE.MathUtils.clamp(
      lookCurrent.x + pointerCurrent.x * 0.045,
      -yawLimit,
      yawLimit,
    );
    const pitch = THREE.MathUtils.clamp(lookCurrent.y + pointerCurrent.y * 0.025, -0.18, 0.18);
    desiredPosition.fromArray(interiorPose.position);
    desiredPosition.x += pointerCurrent.x * 0.035;
    desiredPosition.y += pointerCurrent.y * 0.02;
    desiredTarget.set(
      desiredPosition.x + Math.sin(yaw) * lookDistance,
      interiorPose.target[1] + Math.sin(pitch) * 4.5,
      desiredPosition.z - Math.cos(yaw) * lookDistance,
    );
    camera.position.lerp(desiredPosition, damping);
    currentTarget.lerp(desiredTarget, damping);
  }
  updateActiveViewPreset();
  camera.lookAt(currentTarget);

  const focusX = isDriving ? driveState.x : camera.position.x;
  const inside = stage === "interior" || stage === "inspecting";
  const insideJim = inside && activeBuilding === "jim";
  stationScene.root.visible = doorProgress > 0.01;
  if (farm) farm.group.visible = !insideJim;
  if (samBeach) samBeach.group.visible = !insideJim;
  if (nordyBar) nordyBar.group.visible = !insideJim;
  world.group.visible = !insideJim;
  farm?.setActiveLights?.(Math.abs(focusX - 12.8) <= 20 || (inside && activeBuilding === "matt"));
  samBeach?.setActiveLights?.(Math.abs(focusX + 14) <= 20 || (inside && activeBuilding === "sam"));
  nordyBar?.setActiveLights?.(Math.abs(focusX + 28) <= 20 || (inside && activeBuilding === "nordy"));

  const previousDayBlend = dayBlend;
  dayBlend = THREE.MathUtils.lerp(dayBlend, targetBlend, 1 - Math.exp(-5.5 * dt));
  if (Math.abs(dayBlend - targetBlend) <= 0.0005) dayBlend = targetBlend;
  if (Math.abs(dayBlend - previousDayBlend) > 0.002) shadowDirty = true;
  if (lastAppliedDayBlend < 0 || Math.abs(dayBlend - lastAppliedDayBlend) > 0.0005) {
    lighting.setBlend(dayBlend);
    world.setLightingMode("night", 1 - dayBlend);
    vehicles.setLightingMode("night", 1 - dayBlend);
    room.setLightingMode(lightingMode, dayBlend);
    farm?.setLightingMode("day", dayBlend);
    samBeach?.setLightingMode("day", dayBlend);
    nordyBar?.setLightingMode("day", dayBlend);
    scene.environmentIntensity = THREE.MathUtils.lerp(0.18, 0.46, dayBlend);
    lastAppliedDayBlend = dayBlend;
  }

  lighting.update(elapsed);
  world.update(elapsed, dt);
  if (Math.abs(focusX) <= 26 || activeBuilding === "jim") {
    room.update(elapsed, dt);
    stationScene.handles.forEach((handle) => handle.update(elapsed, dt));
  }
  if (farm && (Math.abs(focusX - 12.8) <= 28 || activeBuilding === "matt")) farm.update(elapsed, dt);
  if (samBeach && (Math.abs(focusX + 14) <= 26 || activeBuilding === "sam")) samBeach.update(elapsed, dt);
  if (nordyBar && (Math.abs(focusX + 28) <= 26 || activeBuilding === "nordy")) nordyBar.update(elapsed, dt);
  if (shadowDirty) {
    renderer.shadowMap.needsUpdate = true;
    shadowDirty = false;
    lastShadowUpdateAt = now;
  }
  renderer.render(scene, camera);
  updateProjectedLabels(now);
}

let restoreInterior = false;
try { restoreInterior = window.sessionStorage.getItem(DOOR_STORAGE_KEY) === "1"; } catch { restoreInterior = false; }
const initialAspect = Math.max(container.clientWidth, 1) / Math.max(container.clientHeight, 1);
const initialPose = restoreInterior
  ? CAMERA_POSES.interior
  : getExteriorPose(initialAspect, getAdaptiveFov(initialAspect));
camera.position.fromArray(initialPose.position);
currentTarget.fromArray(initialPose.target);
camera.lookAt(currentTarget);
closeAllDoors();
setDoorProgress("jim", restoreInterior ? 1 : 0);
changeStage(restoreInterior ? "interior" : "exterior");
resize();
updateCursor();

window.addEventListener("resize", resize);
window.addEventListener("keydown", onKeyDown);
window.addEventListener("keyup", onKeyUp);
window.addEventListener("blur", endPointerDrag);
window.addEventListener("pointerdown", markActive, { passive: true });
window.addEventListener("pointermove", markActive, { passive: true });
window.addEventListener("wheel", markActive, { passive: true });
window.addEventListener("touchstart", markActive, { passive: true });
window.addEventListener("visibilitychange", () => {
  if (!document.hidden) markActive();
});
renderer.domElement.addEventListener("pointerdown", onPointerDown);
renderer.domElement.addEventListener("pointermove", onPointerMove);
renderer.domElement.addEventListener("pointerup", onPointerUp);
renderer.domElement.addEventListener("pointercancel", endPointerDrag);
renderer.domElement.addEventListener("pointerleave", onPointerLeave);
renderer.domElement.addEventListener("wheel", onWheel, { passive: false });
renderer.domElement.addEventListener("touchstart", markActive, { passive: true });
animationFrame = window.requestAnimationFrame(animate);

requestAnimationFrame(() => {
  const scheduleIdle = (callback: () => void) => {
    const requestIdle: Window["requestIdleCallback"] | undefined = window.requestIdleCallback;
    if (requestIdle) requestIdle.call(window, callback, { timeout: 1800 });
    else globalThis.setTimeout(callback, 32);
  };
  (["nordy", "sam", "matt"] as BuildingId[]).forEach((building, index) => {
    window.setTimeout(() => scheduleIdle(() => {
      void loadPlot(building).catch(() => undefined);
    }), 600 * (index + 1));
  });
});

window.addEventListener("pagehide", () => {
  window.cancelAnimationFrame(animationFrame);
  audio.dispose();
}, { once: true });
