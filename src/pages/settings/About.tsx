// Settings › About and updates: the version you have, a newer one, the guide and feedback.

import { ExternalLink } from "lucide-react";
import { openUrl } from "../../api";
import { DiscordCard } from "../../DiscordCard";
import { VersionStatus } from "../../UpdateBanner";
import { Card, Row, Toggle } from "./parts";
import type { SectionProps } from "../Settings";

export function AboutSection({ ctx, save }: SectionProps) {
  const { overview } = ctx;
  return (
    <>
      <Card>
        <VersionStatus version={overview.version} />
        <Toggle id="daily" on={overview.settings.checkAppUpdates !== false} onChange={(on) => save({ checkAppUpdates: on })} />
      </Card>
      <Card title="Help and feedback">
        <Row id="guide">
          <button className="btn sm" onClick={() => void openUrl("https://docs.zombeatzmedia.com/modzilla/")}>
            <ExternalLink size={13} /> Read the guide
          </button>
        </Row>
        <div className="set-pad" id="set-feedback">
          <DiscordCard version={overview.version} />
        </div>
      </Card>
      <p className="muted small set-legal">Zom's Modzilla {overview.version} by ZomBeatz Media. MIT license. Not made by or connected with Nexus Mods.</p>
    </>
  );
}
