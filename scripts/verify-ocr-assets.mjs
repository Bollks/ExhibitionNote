import { createReadStream } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import { createHash } from "node:crypto";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const vendorRoot = resolve(root, "src/features/ocr/vendor");
const lock = JSON.parse(
  await readFile(resolve(vendorRoot, "ocr-assets.lock.json"), "utf8"),
);
const pnpmLock = await readFile(resolve(root, "pnpm-lock.yaml"), "utf8");

async function sha256(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

for (const pkg of lock.packages) {
  const packageJson = JSON.parse(
    await readFile(
      resolve(root, "node_modules", pkg.name, "package.json"),
      "utf8",
    ),
  );
  if (packageJson.version !== pkg.version) {
    throw new Error(`ocr_package_missing:${pkg.name}`);
  }
  if (!pnpmLock.includes(`integrity: ${pkg.integrity}`)) {
    throw new Error(`ocr_package_integrity_mismatch:${pkg.name}`);
  }
}

for (const asset of lock.assets) {
  const path = resolve(vendorRoot, asset.relativePath);
  const info = await stat(path);
  if (info.size !== asset.byteLength) {
    throw new Error(`ocr_asset_size_mismatch:${asset.logicalName}`);
  }
  if ((await sha256(path)) !== asset.sha256) {
    throw new Error(`ocr_asset_hash_mismatch:${asset.logicalName}`);
  }
}

console.log("OCR package and asset lock verified.");
