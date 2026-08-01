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

      throw new Error(`Unexpected Tauri command: ${command}`);
    },
  };
}
