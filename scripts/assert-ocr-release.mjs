import { readFile } from "node:fs/promises";

const release = JSON.parse(
  await readFile(
    new URL("../src/generated/ocr-release.json", import.meta.url),
    "utf8",
  ),
);
const keys = Object.keys(release).sort().join(",");
if (keys !== "enabled,failedGates,model,reportSha256,schemaVersion") {
  throw new Error("ocr_release_invalid_shape");
}
if (!release.enabled) {
  const gates = [...release.failedGates].sort();
  const code = gates.includes("not_measured")
    ? "ocr_gate_not_measured"
    : `ocr_gate_failed:${gates.join(",")}`;
  console.error(code);
  process.exit(1);
}
if (!release.reportSha256 || release.failedGates.length) {
  throw new Error("ocr_release_invalid_enabled_decision");
}
