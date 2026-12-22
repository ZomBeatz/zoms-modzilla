// Settings › Appearance and Settings › General.

import { useState } from "react";
import { isDesktop } from "../../api";
import { readUi, saveUi } from "../../deck";
import { Card, Choice, Row, Toggle } from "./parts";
import type { SectionProps } from "../Settings";

type Theme = "system" | "light" | "dark";

function readTheme(): Theme {
  try {
    const t = localStorage.getItem("zoms-modzilla:theme");
    return t === "light" || t === "dark" ? t : "system";
  } catch {
    return "system";
  }
}

function setTheme(t: Theme) {
  try {
    if (t === "system") localStorage.removeItem("zoms-modzilla:theme");
    else localStorage.setItem("zoms-modzilla:theme", t);
  } catch {
    /* no storage */
  }
  if (t === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = t;
}

export function AppearanceSection({ ctx, save }: SectionProps) {
  const [theme, setThemeState] = useState<Theme>(readTheme());
  const [ui, setUi] = useState(readUi());
  return (
    <Card>
      <Row id="theme">
        <Choice
          label="Theme"
          value={theme}
          onChange={(t) => {
            setTheme(t);
            setThemeState(t);
          }}
          options={[
            ["system", "Match my computer"],
            ["light", "Light"],
            ["dark", "Dark"],
          ]}
        />
      </Row>
      <Row id="size" label>
        <select
          value={ui.scale}
          onChange={(e) => {
            const next = { ...readUi(), scale: Number(e.target.value) };
            setUi(next);
            saveUi(next);
          }}
          aria-label="Size"
        >
          <option value={0}>Usual</option>
          {[0.9, 1, 1.1, 1.2, 1.3, 1.5].map((x) => (
            <option key={x} value={x}>
              {Math.round(x * 100)}%
            </option>
          ))}
        </select>
      </Row>
      <Row id="adult">
        <Choice
          label="Adult mods"
          value={ctx.overview.settings.adultContent ?? "blur"}
          onChange={(v) => save({ adultContent: v })}
          options={[
            ["show", "Show"],
            ["blur", "Blur pictures"],
            ["hide", "Hide in Browse"],
          ]}
        />
      </Row>
    </Card>
  );
}

const ACTIVITY_KINDS: [string, string][] = [
  ["failed", "Downloads that didn't finish"],
  ["updates", "Updates found"],
  ["gone", "Mods gone from Nexus Mods"],
  ["worse", "Profiles with more to fix"],
  ["played", "Time played"],
  ["quickExit", "Games that closed right after starting"],
  ["saves", "Saves switched"],
];

export function GeneralSection({ ctx, save }: SectionProps) {
  const s = ctx.overview.settings;
  const off = s.activityOff ?? [];
  return (
    <>
      {isDesktop && (
        <Card title="Starting and closing" note="Closing the window while files download keeps them going in the system tray. Zom's Modzilla closes itself, with a notification, when they're done.">
          <Toggle id="startup" on={!!s.startWithComputer} onChange={(on) => save({ startWithComputer: on })} />
          <Toggle id="tray" on={!!s.startHidden} onChange={(on) => save({ startHidden: on })} />
        </Card>
      )}
      <Card title="Activity">
        <Row
          id="activity"
          below={
            <span className="set-checks">
              {ACTIVITY_KINDS.map(([k, label]) => (
                <label key={k} className="check">
                  <input type="checkbox" checked={!off.includes(k)} onChange={(e) => save({ activityOff: e.target.checked ? off.filter((x) => x !== k) : [...off, k] })} /> {label}
                </label>
              ))}
            </span>
          }
        />
      </Card>
      <Card title="First steps">
        <Row id="setup">
          <button
            className="btn sm"
            onClick={() => {
              try {
                localStorage.setItem("zoms-modzilla:setup-show", "1");
                localStorage.removeItem("zoms-modzilla:setup-hidden");
              } catch {
                /* no storage */
              }
              ctx.go("downloads");
              location.reload();
            }}
          >
            Show it again
          </button>
        </Row>
      </Card>
    </>
  );
}
