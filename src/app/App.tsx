import { useEffect, useState } from "react";
import { getStartupStatus } from "../features/settings/api/startup";
import { AppRoutes } from "./routes";
import type { StartupState } from "./AppShell";
import type { StartupStatus } from "../shared/contracts/startup";

export function App() {
  const [startupState, setStartupState] = useState<
    StartupState | StartupStatus
  >("loading");

  useEffect(() => {
    let active = true;

    void getStartupStatus().then(
      (status) => {
        if (active) {
          setStartupState(status);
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
