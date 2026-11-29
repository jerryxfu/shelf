import {useState} from "react";

import {type General, restartShelf, saveTheme, setModule} from "./api.ts";
import {Problem, Section, Switch, Title} from "./controls.tsx";
import type {Theme} from "../panel/api.ts";
import {THEMES, useSystemDark, wearTheme} from "../panel/theme.ts";
import {isMac} from "../platform.ts";

type Props = {
    general: General;
    /** A change was kept: this is the page as it is now. */
    onChanged(general: General): void;
};

const MODES = ["light", "dark"] as const;

const capital = (name: string) => name.charAt(0).toUpperCase() + name.slice(1);

/** The modules, each with its switch, and the theme for each of the system's two modes. */
export default function GeneralPage({general, onChanged}: Props) {
    // One plain line when a change could not be kept.
    const [note, setNote] = useState<string>();
    const systemDark = useSystemDark();

    const keep = (change: Promise<General>) => {
        change.then((next) => {
            setNote(undefined);
            onChanged(next);
        }, (error: unknown) => setNote(String(error)));
    };
    const wear = (theme: Theme) => {
        // On the window at once. The file follows.
        wearTheme(theme);
        onChanged({...general, theme});
        keep(saveTheme(theme));
    };

    if (general.problem !== null) {
        return (
            <>
                <Title>General</Title>
                <Problem text={general.problem}/>
            </>
        );
    }

    // A switch counts from the next start: until then, a module runs or not as it did.
    const waits = general.modules.some((module) => module.on !== module.running);

    return (
        <>
            <Title>General</Title>
            {note && <p className="set_note">{note}</p>}

            <Section title="Modules"/>
            <div className="set_card">
                {general.modules.map((module) => (
                    <div key={module.id} className="set_line">
                        <span className="set_text">
                            <span>{module.name}</span>
                            <small>{module.about}</small>
                        </span>
                        <Switch on={module.on} label={module.name}
                                onChange={(on) => keep(setModule(module.id, on))}/>
                    </div>
                ))}
                {waits && (
                    <div className="set_line set_line--note">
                        <span className="set_text">This takes effect when Shelf starts again.</span>
                        <button className="set_btn" onClick={() => restartShelf().catch(console.error)}>
                            Restart Shelf
                        </button>
                    </div>
                )}
            </div>
            <p className="set_hint">A module that is off starts nothing and shows nothing.</p>

            <Section title="Theme"/>
            <div className="set_card">
                {MODES.map((mode) => (
                    <div key={mode}>
                        <div className="set_swatch_label">
                            When {isMac ? "the Mac" : "Windows"} is in <b>{mode} mode</b>
                            {(mode === "dark") === systemDark && " (now)"}
                        </div>
                        <div className="set_swatches">
                            {THEMES[mode].map((name) => (
                                <button key={name} className="set_swatch"
                                        aria-pressed={general.theme[mode] === name}
                                        onClick={() => wear({...general.theme, [mode]: name})}>
                                    <i className="theme_swatch" data-name={name} data-mode={mode}/>
                                    {capital(name)}
                                </button>
                            ))}
                        </div>
                    </div>
                ))}
            </div>
        </>
    );
}
