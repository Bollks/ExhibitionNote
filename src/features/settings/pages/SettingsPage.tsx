import { useEffect, useState } from "react";
import type { AppSettings } from "../../../shared/contracts/settings";
import { getAppSettings, updateAppSettings } from "../api/settings";
import { GeneralSettingsForm } from "../components/GeneralSettingsForm";
import { DeepSeekCredentialForm } from "../components/DeepSeekCredentialForm";
import { BackupRestorePanel } from "../../backup/components/BackupRestorePanel";
import { ImportExportPanel } from "../../transfer/components/ImportExportPanel";

export function SettingsPage() {
  const [settings, setSettings] = useState<AppSettings>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    void getAppSettings()
      .then(setSettings)
      .catch(() => setError("设置加载失败。"));
  }, []);

  if (error) return <p role="alert">{error}</p>;
  if (!settings) return <p role="status">正在加载设置…</p>;
  return (
    <div className="settings-layout">
      <GeneralSettingsForm
        initialSettings={settings}
        onSave={async (request) => {
          const saved = await updateAppSettings(request);
          setSettings(saved);
          return saved;
        }}
      />
      <DeepSeekCredentialForm />
      <BackupRestorePanel />
      <ImportExportPanel />
    </div>
  );
}
