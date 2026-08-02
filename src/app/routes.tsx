import { HashRouter, Navigate, Route, Routes } from "react-router";
import { CalendarPage } from "../features/calendar/pages/CalendarPage";
import { AddExhibitionPage } from "../features/exhibitions/pages/AddExhibitionPage";
import { ExhibitionListPage } from "../features/exhibitions/pages/ExhibitionListPage";
import { ExhibitionDetailPage } from "../features/exhibitions/pages/ExhibitionDetailPage";
import { EditExhibitionPage } from "../features/exhibitions/pages/EditExhibitionPage";
import { SettingsPage } from "../features/settings/pages/SettingsPage";
import { RecoveryRequiredPage } from "../features/settings/pages/RecoveryRequiredPage";
import type { StartupStatus } from "../shared/contracts/startup";
import { AppShell, type StartupState } from "./AppShell";

interface AppRoutesProps {
  startupState: StartupState | StartupStatus;
}

export function AppRoutes({ startupState }: AppRoutesProps) {
  if (
    typeof startupState !== "string" &&
    startupState.mode === "recovery_required"
  ) {
    return <RecoveryRequiredPage reason={startupState.reason} />;
  }

  const shellState = typeof startupState === "string" ? startupState : "ready";

  return (
    <HashRouter>
      <Routes>
        <Route element={<AppShell startupState={shellState} />}>
          <Route index element={<Navigate replace to="/calendar" />} />
          <Route path="/calendar" element={<CalendarPage />} />
          <Route path="/exhibitions" element={<ExhibitionListPage />} />
          <Route path="/exhibitions/new" element={<AddExhibitionPage />} />
          <Route path="/exhibitions/:id" element={<ExhibitionDetailPage />} />
          <Route
            path="/exhibitions/:id/edit"
            element={<EditExhibitionPage />}
          />
          <Route path="/settings" element={<SettingsPage />} />
          <Route path="*" element={<Navigate replace to="/calendar" />} />
        </Route>
      </Routes>
    </HashRouter>
  );
}
