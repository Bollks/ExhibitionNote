interface FeaturePendingPanelProps {
  title: string;
}

export function FeaturePendingPanel({ title }: FeaturePendingPanelProps) {
  return (
    <section aria-labelledby="feature-pending-title" className="pending-panel">
      <h1 id="feature-pending-title">{title}</h1>
      <p>该功能正在准备中。</p>
    </section>
  );
}
