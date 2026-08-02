import { useRef, useState } from "react";
import {
  appSettingsSchema,
  type AppSettings,
  type UpdateAppSettingsRequest,
} from "../../../shared/contracts/settings";

interface GeneralSettingsFormProps {
  initialSettings: AppSettings;
  onSave: (request: UpdateAppSettingsRequest) => Promise<AppSettings>;
}

const retentionFields = [
  ["dailyRetention", "每日保留份数"],
  ["weeklyRetention", "每周保留份数"],
  ["safetyRetention", "安全保留份数"],
] as const;

export function GeneralSettingsForm({
  initialSettings,
  onSave,
}: GeneralSettingsFormProps) {
  const [settings, setSettings] = useState(initialSettings);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string>();
  const submitting = useRef(false);

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (submitting.current) return;
    const parsed = appSettingsSchema.safeParse({
      ...settings,
      deepseekModel: settings.deepseekModel.trim(),
    });
    if (!parsed.success) {
      const issue = parsed.error.issues[0];
      const label = retentionFields.find(
        ([key]) => String(issue.path.at(-1)) === key,
      )?.[1];
      setError(label ? `${label}必须在 1 到 100 之间。` : "请检查设置内容。");
      return;
    }
    submitting.current = true;
    setSaving(true);
    setError(undefined);
    try {
      setSettings(await onSave(parsed.data));
    } catch {
      setError("设置保存失败，请稍后重试。");
    } finally {
      submitting.current = false;
      setSaving(false);
    }
  }

  return (
    <form className="settings-form" noValidate onSubmit={submit}>
      <h1>设置</h1>
      <label>
        默认时区
        <input
          disabled={saving}
          onChange={(event) =>
            setSettings({ ...settings, defaultTimeZone: event.target.value })
          }
          type="text"
          value={settings.defaultTimeZone}
        />
      </label>
      <label>
        DeepSeek 模型名称
        <input
          disabled={saving}
          maxLength={200}
          onChange={(event) =>
            setSettings({ ...settings, deepseekModel: event.target.value })
          }
          type="text"
          value={settings.deepseekModel}
        />
      </label>
      <p>
        自动备份间隔：每 {settings.backupPolicy.automaticIntervalHours} 小时
      </p>
      {retentionFields.map(([key, label]) => (
        <label key={key}>
          {label}
          <input
            disabled={saving}
            max={100}
            min={1}
            onChange={(event) =>
              setSettings({
                ...settings,
                backupPolicy: {
                  ...settings.backupPolicy,
                  [key]: Number.isNaN(event.target.valueAsNumber)
                    ? 0
                    : event.target.valueAsNumber,
                },
              })
            }
            type="number"
            value={settings.backupPolicy[key]}
          />
        </label>
      ))}
      {error ? <p role="alert">{error}</p> : null}
      <button disabled={saving} type="submit">
        {saving ? "正在保存" : "保存设置"}
      </button>
    </form>
  );
}
