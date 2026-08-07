import { constants, createReadStream } from "node:fs";
import {
  copyFile,
  mkdir,
  open,
  readFile,
  rename,
  stat,
} from "node:fs/promises";
import { createHash, randomUUID } from "node:crypto";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const vendorRoot = resolve(root, "src/features/ocr/vendor");
const lock = JSON.parse(
  await readFile(resolve(vendorRoot, "ocr-assets.lock.json"), "utf8"),
);

async function sha256(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

async function verify(path, asset) {
  const info = await stat(path);
  if (info.size !== asset.byteLength || (await sha256(path)) !== asset.sha256) {
    throw new Error(`ocr_asset_mismatch:${asset.logicalName}`);
  }
}

for (const asset of lock.assets) {
  const target = resolve(vendorRoot, asset.relativePath);
  await mkdir(dirname(target), { recursive: true });
  try {
    await verify(target, asset);
    continue;
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
  }
  const temp = `${target}.${randomUUID()}.tmp`;
  if (asset.url) {
    const response = await fetch(asset.url, { redirect: "follow" });
    if (!response.ok || !response.body) {
      throw new Error(`ocr_asset_download_failed:${asset.logicalName}`);
    }
    const file = await open(temp, "wx");
    try {
      for await (const chunk of response.body) await file.write(chunk);
      await file.sync();
    } finally {
      await file.close();
    }
  } else {
    const source = resolve(
      root,
      "node_modules/onnxruntime-web/dist",
      asset.logicalName,
    );
    await copyFile(source, temp, constants.COPYFILE_EXCL);
  }
  await verify(temp, asset);
  await rename(temp, target);
}

console.log("OCR assets are vendored and verified.");
