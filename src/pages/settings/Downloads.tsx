// Settings › Downloads: how fast, when, what happens when one fails, and unpacking.

import { isDesktop, type Settings } from "../../api";
import { Stepper } from "../../ui";
import { LIMITS } from "../Downloads";
import { Card, Choice, Row, Toggle } from "./parts";
import type { SectionProps } from "../Settings";

function Hours({ from, to, onFrom, onTo }: { from: number; to: number; onFrom: (h: number) => void; onTo: (h: number) => void }) {
  const pick = (value: number, onChange: (h: number) => void, label: string) => (
    <select value={value} onChange={(e) => onChange(Number(e.target.value))} aria-label={label}>
      {Array.from({ length: 24 }, (_, h) => (
        <option key={h} value={h}>
          {String(h).padStart(2, "0")}:00
        </option>
      ))}
    </select>
  );
  return (
    <>
      {pick(from, onFrom, "From")}
      <span className="muted">to</span>
      {pick(to, onTo, "To")}
    </>
  );
}

export function DownloadsSection({ ctx, save }: SectionProps) {
  const { overview } = ctx;
  const s = overview.settings;
  const several = s.mode === "concurrent" || (s.mode === "auto" && !!overview.user?.isPremium);
  return (
    <>
      <Card title="Speed and order">
        <Row id="mode">
          <Choice
            label="How files download"
            value={s.mode}
            onChange={(mode) => save({ mode })}
            options={[
              ["auto", "Match my account"],
              ["sequential", "One at a time"],
              ["concurrent", "Several at once"],
            ]}
          />
        </Row>
        <Row id="atOnce" disabled={!several} hint={several ? undefined : "Only used when several download at once."}>
          <Stepper label="downloads at once" value={s.maxConcurrent} min={1} max={8} disabled={!several} onChange={(n) => save({ maxConcurrent: n })} />
        </Row>
        <Row id="speed" label>
          <select value={s.speedLimit} onChange={(e) => save({ speedLimit: Number(e.target.value) })} aria-label="Speed limit">
            {LIMITS.map(([v, label]) => (
              <option key={v} value={v}>
                {label}
              </option>
            ))}
          </select>
        </Row>
        <Row id="timed">
          <select value={s.timedLimit ?? 0} onChange={(e) => save({ timedLimit: Number(e.target.value) })} aria-label="Speed limit for some hours">
            {LIMITS.map(([v, label]) => (
              <option key={v} value={v}>
                {v === 0 ? "Off" : label}
              </option>
            ))}
          </select>
          {!!s.timedLimit && <Hours from={s.timedFrom ?? 0} to={s.timedTo ?? 0} onFrom={(h) => save({ timedFrom: h })} onTo={(h) => save({ timedTo: h })} />}
        </Row>
      </Card>

      <Card title="When to download">
        <Row id="hours">
          <Hours from={s.hoursFrom ?? 0} to={s.hoursTo ?? 0} onFrom={(h) => save({ hoursFrom: h })} onTo={(h) => save({ hoursTo: h })} />
        </Row>
        <Row id="playing" label>
          <select value={s.whilePlaying ?? "carry"} onChange={(e) => save({ whilePlaying: e.target.value as Settings["whilePlaying"] })} aria-label="While a game is running">
            <option value="carry">Carry on</option>
            <option value="hold">Hold new downloads</option>
            <option value="pause">Pause downloads</option>
          </select>
        </Row>
        <Row id="battery" label>
          <select value={s.batteryFloor ?? 0} onChange={(e) => save({ batteryFloor: Number(e.target.value) })} aria-label="Battery level downloads wait below">
            <option value={0}>Download at any charge</option>
            {[10, 20, 30, 50].map((n) => (
              <option key={n} value={n}>
                Wait below {n}%
              </option>
            ))}
          </select>
        </Row>
        {isDesktop && (
          <Row id="resume" label>
            <select value={s.resumeOnStart ?? "yes"} onChange={(e) => save({ resumeOnStart: e.target.value as "yes" | "no" })} aria-label="Unfinished downloads at start">
              <option value="yes">Carry on</option>
              <option value="no">Keep paused</option>
            </select>
          </Row>
        )}
      </Card>

      <Card title="If something goes wrong">
        <Toggle id="retry" on={s.autoRetry} onChange={(on) => save({ autoRetry: on })} />
        <Toggle id="later" on={!!s.retryLater} disabled={!s.autoRetry} onChange={(on) => save({ retryLater: on })} />
        <Toggle id="verify" on={!!s.verifyDownloads} onChange={(on) => save({ verifyDownloads: on })} />
      </Card>

      <Card title="Unpacking">
        <Toggle id="unpack" on={s.extract} onChange={(on) => save({ extract: on })} />
        <Toggle id="archives" on={s.keepArchives} disabled={!s.extract} onChange={(on) => save({ keepArchives: on })} />
        <Toggle id="charger" on={!!s.unpackOnPower} onChange={(on) => save({ unpackOnPower: on })} />
      </Card>
    </>
  );
}
