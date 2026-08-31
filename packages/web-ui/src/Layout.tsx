import { ReactNode, useState } from "react";
import { NavLink, Outlet } from "react-router-dom";
import AskStudio from "./AskStudio";
import {
  IconBox,
  IconChevron,
  IconChip,
  IconFlask,
  IconGear,
  IconHome,
  IconNetwork,
  IconPulse,
  IconShield,
  IconTracks,
  IconWrench,
} from "./icons";

interface NavEntry {
  to: string;
  label: string;
  icon: ReactNode;
  end?: boolean;
}

const NAV: NavEntry[] = [
  { to: "/", label: "Home", icon: <IconHome />, end: true },
  { to: "/setup", label: "Setup & Doctor", icon: <IconWrench /> },
  { to: "/tracks", label: "Tracks", icon: <IconTracks /> },
  { to: "/models", label: "Models", icon: <IconChip /> },
  { to: "/services", label: "Services", icon: <IconNetwork /> },
  { to: "/labs", label: "Labs", icon: <IconFlask /> },
  { to: "/observability", label: "Observability", icon: <IconPulse /> },
  { to: "/security", label: "Security", icon: <IconShield /> },
  { to: "/artifacts", label: "Artifacts", icon: <IconBox /> },
  { to: "/settings", label: "Settings", icon: <IconGear /> },
];

export default function Layout() {
  const [collapsed, setCollapsed] = useState(false);

  return (
    <div className="app-shell">
      <aside className={`sidebar ${collapsed ? "collapsed" : "expanded"}`}>
        <div className="sidebar-brand">
          <div className="brand-mark" aria-hidden>
            AI
          </div>
          <div className="brand-name">
            Local AI Mastery
            <small>Studio</small>
          </div>
        </div>
        <nav className="sidebar-nav" aria-label="Main navigation">
          {NAV.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              className={({ isActive }) => `nav-item ${isActive ? "active" : ""}`}
              title={item.label}
            >
              {item.icon}
              <span className="nav-label">{item.label}</span>
            </NavLink>
          ))}
        </nav>
        <div className="sidebar-foot">
          <button
            className="collapse-btn"
            onClick={() => setCollapsed((c) => !c)}
            aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
            aria-expanded={!collapsed}
          >
            <span
              style={{
                display: "inline-flex",
                transform: collapsed ? "none" : "rotate(180deg)",
              }}
            >
              <IconChevron />
            </span>
            <span className="nav-label">Collapse</span>
          </button>
        </div>
      </aside>
      <main className="main">
        <Outlet />
      </main>
      <AskStudio />
    </div>
  );
}
