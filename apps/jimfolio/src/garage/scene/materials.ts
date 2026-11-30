import * as THREE from "three";

export interface ProceduralPBRSet {
  map: THREE.Texture;
  bumpMap: THREE.Texture;
  roughnessMap?: THREE.Texture;
  dispose: () => void;
}

export interface WorkshopTextures {
  concrete: ProceduralPBRSet;
  butcherBlock: ProceduralPBRSet;
  brick: ProceduralPBRSet;
  brushedMetal: ProceduralPBRSet;
  leather: ProceduralPBRSet;
  pegboard: ProceduralPBRSet;
  disposeAll: () => void;
}

type TextureKind = "map" | "bump" | "roughness";

function fallbackTexture(color: number): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = 1;
  canvas.height = 1;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("A 2D canvas context is required to create texture fallbacks.");
  context.fillStyle = `rgb(${color},${color},${color})`;
  context.fillRect(0, 0, 1, 1);
  return canvas;
}

function loadTexture(
  name: string,
  kind: TextureKind,
  requestRender?: () => void,
): THREE.Texture {
  const fallback = kind === "map" ? 150 : kind === "bump" ? 128 : 210;
  const texture: THREE.Texture = new THREE.Texture(fallbackTexture(fallback));
  texture.colorSpace = kind === "map" ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.anisotropy = 2;
  texture.needsUpdate = true;
  new THREE.TextureLoader().load(
    `/textures/${name}_${kind}.webp`,
    (loaded) => {
      texture.image = loaded.image;
      texture.source.needsUpdate = true;
      texture.needsUpdate = true;
      requestRender?.();
    },
    undefined,
    () => requestRender?.(),
  );
  return texture;
}

function createSet(name: string, requestRender?: () => void): ProceduralPBRSet {
  const map = loadTexture(name, "map", requestRender);
  const bumpMap = loadTexture(name, "bump", requestRender);
  const roughnessMap = loadTexture(name, "roughness", requestRender);
  let disposed = false;
  return {
    map,
    bumpMap,
    roughnessMap,
    dispose: () => {
      if (disposed) return;
      disposed = true;
      map.dispose();
      bumpMap.dispose();
      roughnessMap.dispose();
    },
  };
}

export function createWorkshopTextures(requestRender?: () => void): WorkshopTextures {
  const concrete = createSet("concrete", requestRender);
  const butcherBlock = createSet("butcherBlock", requestRender);
  const brick = createSet("brick", requestRender);
  const brushedMetal = createSet("brushedMetal", requestRender);
  const leather = createSet("leather", requestRender);
  const pegboard = createSet("pegboard", requestRender);
  const sets = [concrete, butcherBlock, brick, brushedMetal, leather, pegboard];
  let disposed = false;
  return {
    concrete,
    butcherBlock,
    brick,
    brushedMetal,
    leather,
    pegboard,
    disposeAll: () => {
      if (disposed) return;
      disposed = true;
      sets.forEach((set) => set.dispose());
    },
  };
}
