import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";
import { configDefaults, defineConfig } from "vitest/config";

function sha256(value: string | Uint8Array): string {
  return createHash("sha256").update(value).digest("hex");
}

function releaseEvidencePlugin(): Plugin {
  return {
    name: "exhibition-note-release-evidence",
    generateBundle(_options, bundle) {
      const moduleGraph = Object.entries(bundle)
        .flatMap(([fileName, item]) =>
          item.type === "chunk"
            ? [
                {
                  fileName: fileName.replaceAll("\\", "/"),
                  modules: Object.keys(item.modules)
                    .map((id) => id.replaceAll("\\", "/"))
                    .sort(),
                },
              ]
            : [],
        )
        .sort((a, b) => a.fileName.localeCompare(b.fileName));
      const inventory = Object.entries(bundle)
        .map(([fileName, item]) => {
          const bytes =
            item.type === "chunk"
              ? Buffer.from(item.code)
              : Buffer.from(
                  typeof item.source === "string" ? item.source : item.source,
                );
          return {
            path: fileName.replaceAll("\\", "/"),
            byteLength: bytes.byteLength,
            sha256: sha256(bytes),
          };
        })
        .sort((a, b) => a.path.localeCompare(b.path));
      this.emitFile({
        type: "asset",
        fileName: "module-graph.json",
        source: `${JSON.stringify(moduleGraph, null, 2)}\n`,
      });
      this.emitFile({
        type: "asset",
        fileName: "resource-inventory.json",
        source: `${JSON.stringify(inventory, null, 2)}\n`,
      });
    },
  };
}

export default defineConfig(() => {
  const ocrEnabled = process.env.VITE_OCR_ENABLED === "true";
  return {
    plugins: [react(), tailwindcss(), releaseEvidencePlugin()],
    resolve: {
      alias: {
        "@ocr-runtime": fileURLToPath(
          new URL(
            ocrEnabled
              ? "./src/features/ocr/runtime/real.ts"
              : "./src/features/ocr/runtime/disabled.ts",
            import.meta.url,
          ),
        ),
      },
    },
    build: {
      sourcemap: false,
      outDir: process.env.VITE_OUT_DIR || "dist",
      rollupOptions: {
        output: {
          assetFileNames(assetInfo) {
            const name = assetInfo.names[0] ?? "asset";
            if (name.startsWith("PP-OCRv6_small_")) {
              return "assets/ocr/models/[name][extname]";
            }
            if (name.startsWith("ort-wasm-simd-threaded.")) {
              return "assets/ocr/ort/[name][extname]";
            }
            return "assets/[name]-[hash][extname]";
          },
        },
      },
    },
    server: {
      strictPort: true,
    },
    test: {
      environment: "jsdom",
      exclude: [...configDefaults.exclude, "e2e/**"],
      setupFiles: ["./src/test/setup.ts"],
      alias: {
        "@tauri-apps/api/core": fileURLToPath(
          new URL("./src/test/tauri.ts", import.meta.url),
        ),
        "@ocr-runtime": fileURLToPath(
          new URL("./src/features/ocr/runtime/disabled.ts", import.meta.url),
        ),
      },
    },
  };
});
