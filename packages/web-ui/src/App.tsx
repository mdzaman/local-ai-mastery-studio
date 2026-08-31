import { useEffect, useState } from "react";
import { Route, Routes } from "react-router-dom";
import { api, Health } from "./api";
import Layout from "./Layout";
import { Spinner } from "./ui";
import ArtifactsPage from "./pages/Artifacts";
import DayWorkspace from "./pages/DayWorkspace";
import Home from "./pages/Home";
import Labs from "./pages/Labs";
import Models from "./pages/Models";
import NotFound from "./pages/NotFound";
import ObservabilityPage from "./pages/Observability";
import SecurityPage from "./pages/Security";
import Services from "./pages/Services";
import Settings from "./pages/Settings";
import Setup from "./pages/Setup";
import TrackDetail from "./pages/TrackDetail";
import Tracks from "./pages/Tracks";

type Gate =
  | { phase: "checking" }
  | { phase: "unreachable" }
  | { phase: "ready"; health: Health };

export default function App() {
  const [gate, setGate] = useState<Gate>({ phase: "checking" });

  const check = () => {
    setGate({ phase: "checking" });
    api
      .health()
      .then((health) => setGate({ phase: "ready", health }))
      .catch(() => setGate({ phase: "unreachable" }));
  };

  useEffect(check, []);

  if (gate.phase === "checking") {
    return (
      <div className="fullpage-center">
        <div className="inner">
          <Spinner />
          <h1>Connecting to Studio…</h1>
          <p>Looking for the aimasteryd daemon on 127.0.0.1.</p>
        </div>
      </div>
    );
  }

  if (gate.phase === "unreachable") {
    return (
      <div className="fullpage-center">
        <div className="inner">
          <h1>Daemon unreachable</h1>
          <p>
            The Studio daemon (aimasteryd) is not responding on the loopback
            interface. Start it, then retry. Nothing leaves your machine — the
            daemon only binds 127.0.0.1.
          </p>
          <button className="btn primary" onClick={check}>
            Retry connection
          </button>
        </div>
      </div>
    );
  }

  return (
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<Home />} />
        <Route path="/setup" element={<Setup />} />
        <Route path="/tracks" element={<Tracks />} />
        <Route path="/tracks/:trackId" element={<TrackDetail />} />
        <Route path="/tracks/:trackId/day/:n" element={<DayWorkspace />} />
        <Route path="/models" element={<Models />} />
        <Route path="/services" element={<Services />} />
        <Route path="/labs" element={<Labs />} />
        <Route path="/observability" element={<ObservabilityPage />} />
        <Route path="/security" element={<SecurityPage />} />
        <Route path="/artifacts" element={<ArtifactsPage />} />
        <Route path="/settings" element={<Settings health={gate.health} />} />
        <Route path="*" element={<NotFound />} />
      </Route>
    </Routes>
  );
}
