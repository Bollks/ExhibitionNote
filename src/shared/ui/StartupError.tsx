export function StartupError() {
  return (
    <section
      aria-labelledby="startup-error-title"
      className="startup-error"
      role="alert"
    >
      <h1 id="startup-error-title">无法启动应用</h1>
      <p>请稍后重试。</p>
    </section>
  );
}
