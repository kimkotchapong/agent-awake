import React, { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

type Status =
  | { state: "off" }
  | { state: "on"; started_at: string; touched_scheme_count: number }
  | { state: "restore_needed"; started_at: string; touched_scheme_count: number };

type DoctorReport = {
  os: string;
  platform: string;
  active_scheme?: string;
  lid_actions?: { ac: number; dc: number };
  system_sleep_supported: boolean;
  lid_action_supported: boolean;
  lid_action_hidden: boolean;
  restore_supported: boolean;
  restore_state_exists: boolean;
  recommended_fix?: string;
  platform_notes: string[];
  warnings: string[];
};

function App() {
  const [status, setStatus] = useState<Status>({ state: "off" });
  const [doctor, setDoctor] = useState<DoctorReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function refresh() {
    setStatus(await invoke<Status>("status"));
    setDoctor(await invoke<DoctorReport>("doctor"));
  }

  async function toggle() {
    setBusy(true);
    setError(null);
    try {
      const nextStatus = await invoke<Status>(status.state === "on" ? "turn_off" : "turn_on");
      setStatus(nextStatus);
      setDoctor(await invoke<DoctorReport>("doctor"));
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy(false);
    }
  }

  async function runDoctor() {
    setDoctor(await invoke<DoctorReport>("doctor"));
  }

  useEffect(() => {
    refresh();
  }, []);

  const isOn = status.state === "on";

  return (
    <main className="shell">
      <section className="status-band" data-state={status.state}>
        <p>Laptop stay-awake mode</p>
        <h1>{labelFor(status)}</h1>
        <span>{summaryFor(status)}</span>
      </section>

      <div className="actions">
        <button className="primary" onClick={toggle} disabled={busy}>
          {isOn ? "Turn Off" : "Keep My Work Running"}
        </button>
        <button onClick={refresh}>Check Again</button>
        <button onClick={runDoctor}>Show Details</button>
      </div>

      {error ? <p className="error">{error}</p> : null}

      <section className="details">
        {status.state !== "off" ? (
          <>
            <div>
              <span>Started</span>
              <strong>{status.started_at}</strong>
            </div>
            <div>
              <span>Power plans protected</span>
              <strong>{status.touched_scheme_count}</strong>
            </div>
          </>
        ) : (
          <p>
            Ready when you are. Turn this on before you close the lid, unplug, or leave an AI agent
            working.
          </p>
        )}
      </section>

      {doctor ? (
        <section className="doctor">
          <h2>Details</h2>
          <p>Platform: {doctor.platform}</p>
          <p>OS: {doctor.os}</p>
          <p>Current power plan: {doctor.active_scheme ?? "unknown"}</p>
          <p>Can keep system awake: {doctor.system_sleep_supported ? "yes" : "no"}</p>
          <p>Can control lid close: {doctor.lid_action_supported ? "yes" : "no"}</p>
          <p>Windows hides this setting: {doctor.lid_action_hidden ? "yes" : "no"}</p>
          <p>
            Lid close setting:{" "}
            {doctor.lid_actions
              ? `plugged in = ${plainLidAction(doctor.lid_actions.ac)}, battery = ${plainLidAction(
                  doctor.lid_actions.dc
                )}`
              : "unknown"}
          </p>
          <p>Can restore changed settings: {doctor.restore_supported ? "yes" : "no"}</p>
          <p>Saved settings to restore: {doctor.restore_state_exists ? "yes" : "no"}</p>
          <p>Meaning: {doctor.recommended_fix ?? "nothing to fix right now"}</p>
          {doctor.platform_notes.length > 0 ? (
            <ul>
              {doctor.platform_notes.map((note) => (
                <li key={note}>{note}</li>
              ))}
            </ul>
          ) : null}
          {doctor.warnings.length > 0 ? (
            <ul>
              {doctor.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          ) : null}
        </section>
      ) : null}
    </main>
  );
}

function labelFor(status: Status) {
  switch (status.state) {
    case "on":
      return "On";
    case "restore_needed":
      return "Needs Restore";
    case "off":
      return "Off";
  }
}

function summaryFor(status: Status) {
  switch (status.state) {
    case "on":
      return "You can close the lid or unplug. Leave this app running.";
    case "restore_needed":
      return "The app saved old settings and should put them back before you start again.";
    case "off":
      return "One click keeps long-running agent work alive.";
  }
}

function plainLidAction(value: number) {
  switch (value) {
    case 0:
      return "do nothing";
    case 1:
      return "sleep";
    case 2:
      return "hibernate";
    case 3:
      return "shut down";
    default:
      return `unknown (${value})`;
  }
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
