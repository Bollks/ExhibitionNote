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
  {
    key: "dailyRetention",
    label: "每日保留份数",
    help: "最近若干个不同日期，各保留当天最新的一份自动备份。",
  },
  {
    key: "weeklyRetention",
    label: "每周保留份数",
    help: "最近若干个自然周，各额外保留该周最新的一份自动备份。",
  },
  {
    key: "safetyRetention",
    label: "安全保留份数",
    help: "数据库升级、导入或恢复前生成的安全备份，各类型保留的份数。",
  },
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
        ({ key }) => String(issue.path.at(-1)) === key,
      )?.label;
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
      <p className="settings-intro">管理应用的常用设置和本地备份策略。</p>
      <label htmlFor="default-time-zone">默认时区</label>
      <input
        id="default-time-zone"
        disabled={saving}
        onChange={(event) =>
          setSettings({ ...settings, defaultTimeZone: event.target.value })
        }
        type="text"
        value={settings.defaultTimeZone}
      />
      <label htmlFor="deepseek-model">DeepSeek 模型名称</label>
      <input
        id="deepseek-model"
        disabled={saving}
        maxLength={200}
        onChange={(event) =>
          setSettings({ ...settings, deepseekModel: event.target.value })
        }
        type="text"
        value={settings.deepseekModel}
      />
      <section
        className="backup-policy"
        aria-labelledby="backup-policy-heading"
      >
        <h2 id="backup-policy-heading">自动备份策略</h2>
        <p className="settings-help">
          应用每 30 分钟检查一次；距离上次成功自动备份满 24
          小时后创建新备份。下面的数字决定旧备份保留多少份。
        </p>
        <div className="retention-grid">
          {retentionFields.map(({ key, label, help }) => {
            const inputId = `backup-${key}`;
            const helpId = `${inputId}-help`;
            return (
              <div className="settings-field" key={key}>
                <label htmlFor={inputId}>{label}</label>
                <input
                  aria-describedby={helpId}
                  id={inputId}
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
                <p className="field-help" id={helpId}>
                  {help}
                </p>
              </div>
            );
          })}
        </div>
      </section>
      {error ? <p role="alert">{error}</p> : null}
      <button disabled={saving} type="submit">
        {saving ? "正在保存" : "保存设置"}
      </button>
    </form>
  );
}
