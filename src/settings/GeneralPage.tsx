import {useState} from "react";

import {type General, readGeneral, restartShelf, saveTheme, setModule} from "./api.ts";
import {Line, Problem, Section, Switch, Title, useLine} from "./controls.tsx";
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
                <Problem text={general.problem} onReset={() => readGeneral().then(onChanged, console.error)}/>
            </>
        );
    }

    // A switch counts from the next start: until then, a module runs or not as it did.
    const waits = general.modules.some((module) => module.on !== module.running);

    return (
        <>
            <Title>General</Title>
            {note && <p className="set_note">{note}</p>}

            <Section title="Modules">
                <div className="set_card">
                    {general.modules.map((module) => (
                        <Line key={module.id} name={module.name} about={module.about}>
                            <Switch on={module.on} label={module.name}
                                    onChange={(on) => keep(setModule(module.id, on))}/>
                        </Line>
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
            </Section>

            <Section title="Theme">
                <div className="set_card">
                    {MODES.map((mode) => (
                        <ThemeLine key={mode} mode={mode} now={(mode === "dark") === systemDark}
                                   chosen={general.theme[mode]}
                                   onChoose={(name) => wear({...general.theme, [mode]: name})}/>
                    ))}
                </div>
            </Section>
        </>
    );
}

type ThemeProps = {
    mode: typeof MODES[number];
    /** Whether the system is in this mode now. */
    now: boolean;
    chosen: string;
    onChoose(name: string): void;
};

/** The themes for one of the system's two modes, as pictures to click. */
function ThemeLine({mode, now, chosen, onChoose}: ThemeProps) {
    const system = isMac ? "the Mac" : "Windows";
    const {hit, out, mark} = useLine([`When ${system} is in ${mode} mode`]);

    return (
        <div className={out ? "set_out" : undefined} data-hit={hit || undefined}>
            <div className="set_swatch_label">
                {mark(`When ${system} is in `)}<b>{mark(`${mode} mode`)}</b>
                {now && " (now)"}
            </div>
            <div className="set_swatches">
                {THEMES[mode].map((name) => (
                    <button key={name} className="set_swatch" aria-pressed={chosen === name}
                            onClick={() => onChoose(name)}>
                        <i className="theme_swatch" data-name={name} data-mode={mode}/>
                        {capital(name)}
                    </button>
                ))}
            </div>
        </div>
    );
}
