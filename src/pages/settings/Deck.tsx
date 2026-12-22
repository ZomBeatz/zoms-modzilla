// Settings › Steam Deck: Game Mode, the controller, and how to do things on one.

import { useEffect, useState } from "react";
import { api, isDesktop } from "../../api";
import { getDevice, readUi, saveUi, type UiMode } from "../../deck";
import { showDeckSetup } from "../../DeckSetup";
import { AddToSteam } from "../AddToSteam";
import { Card, Choice, Row } from "./parts";
import type { SectionProps } from "../Settings";

const TIPS: [string, React.ReactNode][] = [
  ["The controls", <>The D-pad moves, A selects, B goes back, Y plays, L1 and R1 change page, the triggers scroll and ☰ finds anything. If the controller does nothing, pick the <i>Gamepad</i> layout for Zom's Modzilla in Steam's controller settings.</>],
  ["Typing", <>Choosing a text box opens Steam's keyboard. <kbd>STEAM</kbd> + <kbd>X</kbd> opens it any time.</>],
  ["Adding it to Steam by hand", <>In Desktop Mode: Steam › Games › <i>Add a Non-Steam Game to My Library…</i>. In Game Mode it's under Library › Non-Steam.</>],
  ["Downloads", <>The website's Mod manager download button works in Desktop Mode. In Game Mode, paste a mod's or collection's address into Add mod, or use Browse. Premium accounts download straight from the app.</>],
  ["SD cards", <>Mods are linked into a game on the same drive, and copied to another one. For a game on the SD card, the Games page offers <i>Keep its mods on its drive</i>, so nothing is stored twice.</>],
  ["Installing and updating", <>SteamOS keeps its system read-only, so use the AppImage, never the .deb or .rpm. Keep it in ~/Applications. Your library, profiles and settings are in your home folder, so they survive SteamOS updates.</>],
  ["When a modded game won't start", <>Many mod loaders need GE-Proton: add it with ProtonUp-Qt (in Discover), then pick it in the game's Properties › Compatibility.</>],
];

export function DeckSection({ ctx }: SectionProps) {
  const [ui, setUi] = useState(readUi());
  const [dev, setDev] = useState<{ deck: boolean; steamos: boolean; gameMode: boolean } | null>(null);
  useEffect(() => {
    void getDevice().then(setDev);
  }, []);
  return (
    <>
      <Card title={dev?.gameMode ? "Running in Game Mode" : dev?.deck || dev?.steamos ? "This is a Steam Deck" : undefined}>
        <Row id="deckMode">
          <Choice<UiMode>
            label="Steam Deck mode"
            value={ui.mode}
            onChange={(mode) => {
              const next = { ...readUi(), mode };
              setUi(next);
              saveUi(next);
            }}
            options={[
              ["auto", "Automatic"],
              ["deck", "On"],
              ["desktop", "Off"],
            ]}
          />
        </Row>
        {isDesktop && <AddToSteam toast={ctx.toast} />}
        <Row id="deckSetup">
          <button className="btn sm" onClick={showDeckSetup}>
            Show it again
          </button>
        </Row>
      </Card>
      <Card title="Tips" id="deckTips">
        {TIPS.map(([title, text]) => (
          <Row key={title} title={title} hint={text}>
            {title === "Typing" && isDesktop && (
              <button className="btn sm" onClick={() => void api.openSteam("keyboard").catch(() => {})}>
                Try it
              </button>
            )}
          </Row>
        ))}
      </Card>
    </>
  );
}
