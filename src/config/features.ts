import { ocrRuntime } from "@ocr-runtime";

export { ocrRuntime };

export function exposeBuildVariant(): void {
  document.documentElement.dataset.ocrBuild = ocrRuntime.enabled
    ? "enabled"
    : "disabled";
}
