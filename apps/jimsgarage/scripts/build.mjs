import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { performance } from "node:perf_hooks";
import * as esbuild from "esbuild";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const appDir = path.resolve(scriptDir, "..");
const distDir = path.join(appDir, "dist");
const outdir = path.join(distDir, "assets");
const startedAt = performance.now();

rmSync(distDir, { recursive: true, force: true });
mkdirSync(outdir, { recursive: true });

const result = await esbuild.build({
  entryPoints: [path.join(appDir, "src/main.ts"), path.join(appDir, "src/styles.css")],
  bundle: true,
  splitting: true,
  format: "esm",
  minify: true,
  target: "es2022",
  outdir,
  entryNames: "[name]-[hash]",
  chunkNames: "chunk-[name]-[hash]",
  metafile: true,
  absWorkingDir: appDir,
  logLevel: "silent",
});

const publicDir = path.join(appDir, "public");
if (existsSync(publicDir)) {
  for (const entry of readdirSync(publicDir)) {
    cpSync(path.join(publicDir, entry), path.join(distDir, entry), { recursive: true });
  }
}

let scriptName;
let styleName;
for (const [output, metadata] of Object.entries(result.metafile.outputs)) {
  if (!metadata.entryPoint) continue;
  const entryPoint = path.resolve(appDir, metadata.entryPoint);
  if (entryPoint === path.join(appDir, "src/main.ts")) scriptName = path.basename(output);
  if (entryPoint === path.join(appDir, "src/styles.css")) styleName = path.basename(output);
}
if (!scriptName || !styleName) throw new Error("Unable to locate the hashed JavaScript and CSS entry points.");

const scriptTag = `<script type="module" src="/assets/${scriptName}"></script>`;
const styleTag = `<link rel="stylesheet" href="/assets/${styleName}" />`;
const html = readFileSync(path.join(appDir, "index.html"), "utf8")
  .replace("<!--__SCRIPT__-->", scriptTag)
  .replace("<!--__STYLES__-->", styleTag);
writeFileSync(path.join(distDir, "index.html"), html);

const assets = readdirSync(outdir)
  .map((name) => ({ name, bytes: statSync(path.join(outdir, name)).size }))
  .sort((a, b) => a.name.localeCompare(b.name));
for (const asset of assets) console.log(`${asset.name}  ${(asset.bytes / 1024).toFixed(1)} KB`);
console.log(`Built static Jim's Garage in ${((performance.now() - startedAt) / 1000).toFixed(2)}s.`);
