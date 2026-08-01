import { useEffect, useState } from "react";
import { getAppInfo } from "../features/settings/api/appInfo";
import { AppRoutes } from "./routes";
import type { StartupState } from "./AppShell";

export function App() {
  const [startupState, setStartupState] = useState<StartupState>("loading");

  useEffect(() => {
    let active = true;

    void getAppInfo().then(
      () => {
        if (active) {
          setStartupState("ready");
        }
      },
      () => {
        if (active) {
          setStartupState("error");
        }
      },
    );

    return () => {
      active = false;
    };
  }, []);

  return <AppRoutes startupState={startupState} />;
}
