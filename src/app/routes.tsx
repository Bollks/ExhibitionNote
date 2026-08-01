import { HashRouter, Navigate, Route, Routes } from "react-router";
import { CalendarPage } from "../features/calendar/pages/CalendarPage";
import { AddExhibitionPage } from "../features/exhibitions/pages/AddExhibitionPage";
import { ExhibitionListPage } from "../features/exhibitions/pages/ExhibitionListPage";
import { SettingsPage } from "../features/settings/pages/SettingsPage";
import { AppShell, type StartupState } from "./AppShell";

interface AppRoutesProps {
  startupState: StartupState;
}

export function AppRoutes({ startupState }: AppRoutesProps) {
  return (
    <HashRouter>
      <Routes>
        <Route element={<AppShell startupState={startupState} />}>
          <Route index element={<Navigate replace to="/calendar" />} />
          <Route path="/calendar" element={<CalendarPage />} />
          <Route path="/exhibitions" element={<ExhibitionListPage />} />
          <Route path="/exhibitions/new" element={<AddExhibitionPage />} />
          <Route path="/settings" element={<SettingsPage />} />
          <Route path="*" element={<Navigate replace to="/calendar" />} />
        </Route>
      </Routes>
    </HashRouter>
  );
}
