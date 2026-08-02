interface RecoveryRequiredPageProps {
  reason: string;
}

export function RecoveryRequiredPage({ reason }: RecoveryRequiredPageProps) {
  return (
    <main
      aria-labelledby="recovery-title"
      className="app-main recovery-required"
    >
      <p className="app-kicker">ExhibitionNote</p>
      <h1 id="recovery-title">需要恢复数据</h1>
      <p>为保护本地数据，应用没有打开可写数据库。</p>
      <p>恢复原因：{reason}</p>
      <p>备份与恢复功能完成后，这里将提供验证过的恢复选项。</p>
    </main>
  );
}
