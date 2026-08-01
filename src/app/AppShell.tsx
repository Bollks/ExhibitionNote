import { NavLink, Outlet } from "react-router";
import { StartupError } from "../shared/ui/StartupError";

export type StartupState = "loading" | "ready" | "error";

interface AppShellProps {
  startupState: StartupState;
}

const primaryDestinations = [
  { to: "/calendar", label: "日历" },
  { to: "/exhibitions", label: "展览列表" },
  { to: "/exhibitions/new", label: "添加展览" },
  { to: "/settings", label: "设置" },
] as const;

export function AppShell({ startupState }: AppShellProps) {
  return (
    <div className="app-shell">
      <a className="skip-link" href="#main-content">
        跳至主要内容
      </a>
      <header className="app-header">
        <div>
          <p className="app-kicker">ExhibitionNote</p>
          <p className="app-subtitle">本地展览管理</p>
        </div>
        <nav aria-label="主要导航">
          <ul className="primary-navigation">
            {primaryDestinations.map(({ to, label }) => (
              <li key={to}>
                <NavLink
                  className={({ isActive }) =>
                    `nav-link${isActive ? " nav-link-active" : ""}`
                  }
                  end
                  to={to}
                >
                  {label}
                </NavLink>
              </li>
            ))}
          </ul>
        </nav>
      </header>
      <main className="app-main" id="main-content" tabIndex={-1}>
        {startupState === "loading" ? (
          <div aria-live="polite" className="startup-status" role="status">
            正在启动应用…
          </div>
        ) : null}
        {startupState === "error" ? <StartupError /> : null}
        {startupState === "ready" ? <Outlet /> : null}
      </main>
    </div>
  );
}
