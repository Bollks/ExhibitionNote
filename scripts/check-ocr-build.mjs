import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = new Map(
  process.argv.slice(2).reduce((pairs, value, index, values) => {
    if (value.startsWith("--")) pairs.push([value.slice(2), values[index + 1]]);
    return pairs;
  }, []),
);
const variant = args.get("variant");
const directory = resolve(root, args.get("directory") ?? "dist");
if (!new Set(["base", "ocr"]).has(variant)) throw new Error("invalid_variant");

const graph = JSON.parse(
  await readFile(resolve(directory, "module-graph.json"), "utf8"),
);
const inventory = JSON.parse(
  await readFile(resolve(directory, "resource-inventory.json"), "utf8"),
);
const lock = JSON.parse(
  await readFile(
    resolve(root, "src/features/ocr/vendor/ocr-assets.lock.json"),
    "utf8",
  ),
);
const moduleIds = graph.flatMap((chunk) => chunk.modules);
const forbiddenModules = [
  "/@paddleocr/paddleocr-js/",
  "/@techstark/opencv-js/",
  "/onnxruntime-web/",
  "/src/features/ocr/runtime/real.ts",
  "/src/features/ocr/runtime/input.worker.ts",
];

if (variant === "base") {
  for (const marker of forbiddenModules) {
    if (moduleIds.some((id) => id.includes(marker))) {
      throw new Error(`base_contains_ocr_module:${marker}`);
    }
  }
  for (const asset of lock.assets) {
    if (
      inventory.some(
        (entry) =>
          entry.path.endsWith(asset.relativePath) ||
          entry.sha256 === asset.sha256,
      )
    ) {
      throw new Error(`base_contains_ocr_asset:${asset.logicalName}`);
    }
  }
} else {
  for (const marker of forbiddenModules.slice(0, 4)) {
    if (!moduleIds.some((id) => id.includes(marker))) {
      throw new Error(`ocr_missing_module:${marker}`);
    }
  }
  for (const asset of lock.assets) {
    if (!inventory.some((entry) => entry.sha256 === asset.sha256)) {
      throw new Error(`ocr_missing_asset:${asset.logicalName}`);
    }
  }
}

console.log(`${variant} OCR build audit passed.`);
