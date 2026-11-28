// The board. Until step 3.2 builds the shell: the raw status and the event count.
import { useEffect, useState } from "react";

import { useBoard } from "./store/store";

function ago(lastUpdate: number | null, now: number): string {
  if (lastUpdate == null) return "never";
  return `${Math.max(0, Math.round((now - lastUpdate) / 1000))} s ago`;
}

function App() {
  const status = useBoard((s) => s.status);
  const count = useBoard((s) => s.events.length);
  const session = useBoard((s) => s.session);
  const none = useBoard((s) => s.none);
  const connection = useBoard((s) => s.connection);
  const lastUpdate = useBoard((s) => s.lastUpdate);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    // the "last update" line only matters while the connection is down
    if (connection === "open") return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [connection]);
  return (
    <main>
      <h1>ccboard</h1>
      <p data-testid="status">
        {status
          ? `${status.state}${status.doing ? ` · ${status.doing}` : ""}`
          : "no status yet"}
      </p>
      <p data-testid="events">{count} events</p>
      <p data-testid="session">
        {session
          ? (session.title ?? session.id)
          : none
            ? "No Claude Code session found in a project yet."
            : "…"}
      </p>
      <p data-testid="connection">
        {connection}
        {connection !== "open" ? ` · last update ${ago(lastUpdate, now)}` : ""}
      </p>
    </main>
  );
}

export default App;
