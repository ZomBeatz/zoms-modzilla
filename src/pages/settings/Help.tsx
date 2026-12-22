// Settings › Troubleshooting: what this computer has, the log, a report, and leaving.

import { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, Copy, FileDown, FolderOpen } from "lucide-react";
import { api, isDesktop, pickSave, type SystemReport } from "../../api";
import { Card, Row } from "./parts";
import type { SectionProps } from "../Settings";

type T = { toast: (t: string) => void };

/** What this computer has: anything missing first, with the install command for its distro. */
function ThisComputer({ toast }: T) {
  const [r, setR] = useState<SystemReport | null>(null);
  const [all, setAll] = useState(false);
  const load = () => api.systemCheck().then(setR, () => setR(null));
  useEffect(() => {
    void load();
  }, []);
  if (!r) return null;
  const missing = r.items.filter((i) => !i.ok);
  const ready = r.items.filter((i) => i.ok);
  const item = (i: SystemReport["items"][number]) => (
    <Row
      key={i.what}
      title={
        <span className="set-icon">
          {i.ok ? <CheckCircle2 size={15} color="var(--zb-ok)" aria-label="Ready" /> : <AlertCircle size={15} color="var(--zb-warn)" aria-label="Missing" />} {i.what}
        </span>
      }
      hint={i.detail}
      below={
        i.fix && (
          <span className="row gap-sm">
            <code className="mono small sys-cmd">{i.fix}</code>
            <button
              className="btn sm"
              onClick={() =>
                navigator.clipboard.writeText(i.fix!).then(
                  () => toast("Copied. Paste it into a terminal."),
                  () => toast(i.fix!),
                )
              }
            >
              <Copy size={13} /> Copy
            </button>
          </span>
        )
      }
    />
  );
  return (
    <Card id="computer" title={`This computer (${r.distro})`} note={missing.length ? "Zom's Modzilla works without what's missing here, but it's better with it. Copy the command into a terminal, then check again." : "Everything Zom's Modzilla can use is here."}>
      {missing.map(item)}
      {all && ready.map(item)}
      <div className="set-foot">
        <button className="btn sm" aria-expanded={all} onClick={() => setAll(!all)}>
          {all ? "Hide what's ready" : `Show what's ready (${ready.length})`}
        </button>
        {missing.length > 0 && (
          <button className="btn sm" onClick={() => void load()}>
            Check again
          </button>
        )}
      </div>
    </Card>
  );
}

function Logs({ toast }: T) {
  const [text, setText] = useState<string | null>(null);
  const load = () => api.logTail(300).then(setText, (e) => setText((e as Error).message));
  return (
    <Row id="logs" below={text !== null && <pre className="log-view">{text || "Nothing logged yet."}</pre>}>
      <button className="btn sm" onClick={() => void load()}>
        {text === null ? "Show the log" : "Refresh"}
      </button>
      {text !== null && (
        <button className="btn sm" onClick={() => navigator.clipboard.writeText(text).then(() => toast("Copied the log"), () => toast("Couldn't copy"))}>
          <Copy size={13} /> Copy
        </button>
      )}
      <button className="btn sm" onClick={() => void api.openLogFolder().catch((e) => toast((e as Error).message))}>
        <FolderOpen size={13} /> Open folder
      </button>
    </Row>
  );
}

/** Before uninstalling: every game back to how it came. */
function Leave({ toast }: T) {
  const [sure, setSure] = useState(false);
  const [busy, setBusy] = useState(false);
  return (
    <Row id="leave">
      {sure ? (
        <>
          <button
            className="btn sm primary"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              try {
                const [done, left] = await api.clearAllGames();
                toast([done.length ? `Took the mods out of ${done.join(", ")}` : "No game had mods in it", left.length ? `Not done: ${left.join("; ")}` : ""].filter(Boolean).join(". "));
              } catch (e) {
                toast((e as Error).message);
              } finally {
                setBusy(false);
                setSure(false);
              }
            }}
          >
            {busy ? "Taking mods out…" : "Yes, take them out"}
          </button>
          <button className="btn sm" disabled={busy} onClick={() => setSure(false)}>
            Cancel
          </button>
        </>
      ) : (
        <button className="btn sm" onClick={() => setSure(true)}>
          Take mods out of every game…
        </button>
      )}
    </Row>
  );
}

export function HelpSection({ ctx }: SectionProps) {
  const { toast } = ctx;
  return (
    <>
      <ThisComputer toast={toast} />
      {isDesktop && (
        <Card title="Getting help">
          <Logs toast={toast} />
          <Row id="report">
            <button
              className="btn sm"
              onClick={async () => {
                const path = await pickSave("Save a report for getting help", "zoms-modzilla-report.json");
                if (path)
                  await api.diagnostics(path).then(
                    () => toast("Saved. Share it when asking for help; it doesn't contain your API key."),
                    (e) => toast((e as Error).message),
                  );
              }}
            >
              <FileDown size={13} /> Save a report…
            </button>
          </Row>
        </Card>
      )}
      {isDesktop && (
        <Card title="Leaving">
          <Leave toast={toast} />
        </Card>
      )}
    </>
  );
}
