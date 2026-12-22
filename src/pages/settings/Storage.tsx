// Settings › Storage: the library folder, each game's own folder and linking, and backups.

import { useState } from "react";
import { FileDown, FileUp } from "lucide-react";
import { api, isDesktop, pickFile, pickFolder, pickSave } from "../../api";
import type { Ctx } from "../../App";
import { bytes } from "../../format";
import { Confirm, DiskBar } from "../../ui";
import { Card, Row, Toggle } from "./parts";
import type { SectionProps } from "../Settings";

/** For each game: where its mods are kept (moved there), and whether they're linked or copied. */
function Games({ ctx, save }: SectionProps) {
  const { overview, setOverview, toast, games } = ctx;
  const s = overview.settings;
  const [busy, setBusy] = useState("");
  const own = s.gameLibraries ?? {};
  const copied = s.copyGames ?? [];
  const move = async (game: string, to: string | null) => {
    setBusy(game);
    try {
      const n = await api.moveGameLibrary(game, to);
      setOverview(await api.overview());
      toast(n ? `Moved ${bytes(n)} of mods. They're used from there now.` : "Done. There were no mods to move yet.");
    } catch (e) {
      toast((e as Error).message);
    } finally {
      setBusy("");
    }
  };
  if (!games.length) return null;
  return (
    <Card id="games" title="For each game" note="Linked mods take no extra space. Pick Copied if a tool changes files inside the game's folder, so your library's copies stay as they were. Move keeps a game's mods in another folder, like one on the game's drive.">
      {games.map((g) => (
        <Row key={g.domain} title={g.name} hint={own[g.domain] ? <span className="mono">{`${own[g.domain]}/${g.domain}`}</span> : "In the library folder"}>
          <select value={copied.includes(g.domain) ? "copy" : "link"} onChange={(e) => save({ copyGames: e.target.value === "copy" ? [...copied, g.domain] : copied.filter((x) => x !== g.domain) })} aria-label={`How ${g.name}'s mods go into the game`}>
            <option value="link">Linked</option>
            <option value="copy">Copied</option>
          </select>
          {isDesktop && (
            <button
              className="btn sm"
              disabled={!!busy}
              onClick={async () => {
                const p = await pickFolder(`Where to keep ${g.name}'s mods`, own[g.domain] ?? s.libraryDir);
                if (p) await move(g.domain, p);
              }}
            >
              {busy === g.domain ? "Moving…" : "Move…"}
            </button>
          )}
          {own[g.domain] && (
            <button className="btn ghost sm" disabled={!!busy} onClick={() => move(g.domain, null)}>
              Back to the library
            </button>
          )}
        </Row>
      ))}
    </Card>
  );
}

function Backup({ toast, setOverview }: Ctx) {
  const [confirm, setConfirm] = useState<string | null>(null);
  return (
    <>
      <Row id="backup">
        <button
          className="btn sm"
          onClick={async () => {
            const d = new Date();
            const path = await pickSave("Save a backup", `Zom's Modzilla backup ${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}.json`);
            if (path) await api.backup(path).then((n) => toast(`Saved a backup (${n} files)`), (e) => toast((e as Error).message));
          }}
        >
          <FileDown size={13} /> Save a backup…
        </button>
        <button
          className="btn sm"
          onClick={async () => {
            const path = await pickFile("Open a Zom's Modzilla backup");
            if (path) setConfirm(path);
          }}
        >
          <FileUp size={13} /> Restore…
        </button>
      </Row>
      {confirm && (
        <Confirm
          title="Restore this backup?"
          body="Your profiles, notes, tags, restore points and settings are replaced by the backup's. This computer's library folder, per-game folders and API key stay as they are. Mods already in games aren't touched; put a profile in again to use it. Save a backup of how things are now first if you might want them back."
          action="Restore"
          onConfirm={async () => {
            try {
              const r = await api.restoreBackup(confirm);
              setOverview(await api.overview());
              toast(`Restored the backup from ${new Date(r.made * 1000).toLocaleDateString()} (${r.files.length} files). Open Profiles to see them.`);
            } catch (e) {
              toast((e as Error).message);
            }
          }}
          onClose={() => setConfirm(null)}
        />
      )}
    </>
  );
}

export function StorageSection(props: SectionProps) {
  const { ctx, save } = props;
  const { overview } = ctx;
  const s = overview.settings;
  return (
    <>
      <Card title="Library">
        <Row
          id="library"
          below={
            <>
              <span className="mono">{s.libraryDir}</span>
              <DiskBar free={overview.freeSpace} total={overview.totalSpace} label="this drive" />
            </>
          }
        >
          {isDesktop && (
            <button
              className="btn sm"
              onClick={async () => {
                const p = await pickFolder("Where to keep downloaded mods", s.libraryDir);
                if (p) await save({ libraryDir: p });
              }}
            >
              Choose…
            </button>
          )}
        </Row>
      </Card>
      <Games {...props} />
      <Card title="Backups">
        {isDesktop && <Backup {...ctx} />}
        <Toggle id="snapshots" on={!!s.snapshotBeforePlay} onChange={(on) => save({ snapshotBeforePlay: on })} />
      </Card>
    </>
  );
}
