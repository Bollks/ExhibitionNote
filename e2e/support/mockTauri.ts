type TauriInternals = {
  invoke: (
    command: string,
    args?: unknown,
    options?: unknown,
  ) => Promise<unknown>;
};

export function installMockTauri() {
  const tauriWindow = window as typeof window & {
    __TAURI_INTERNALS__?: TauriInternals;
  };

  tauriWindow.__TAURI_INTERNALS__ = {
    invoke(command) {
      if (command === "get_app_info") {
        return Promise.resolve({
          appVersion: "0.1.0",
          platform: "windows",
        });
      }

      if (command === "get_startup_status") {
        return Promise.resolve({
          mode: "ready",
          generationId: "018f89f0-8904-7cc5-b824-2f540120f25f",
        });
      }

      if (command === "get_app_settings") {
        return Promise.resolve({
          defaultTimeZone: "Asia/Shanghai",
          deepseekModel: "deepseek-v4-flash",
          backupPolicy: {
            automaticIntervalHours: 24,
            dailyRetention: 7,
            weeklyRetention: 4,
            safetyRetention: 3,
          },
          deepseekNoticeAcknowledged: false,
          ocrBenchmarkResult: null,
        });
      }

      throw new Error(`Unexpected Tauri command: ${command}`);
    },
  };
}
