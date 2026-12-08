// The small pieces the settings pages share.

import {createContext, type ReactNode, useCallback, useContext, useLayoutEffect, useState} from "react";

import {clearStored, readStorage, SETTINGS_FILE, showStorage} from "./api.ts";
import {Marked} from "../panel/Search.tsx";
import {matches} from "../panel/search.ts";
import {fileManager} from "../platform.ts";

// The search of the settings window. A line of a page is known to it by being drawn: `Line`, or `useLine` for a
// line with a shape of its own, takes the line's words, and `Section` gives the title over it. There is no list of
// the settings anywhere else to keep in step.

/** The words typed in the sidebar's bar. None when there is no search. */
export const SearchWords = createContext<readonly string[]>([]);

/** Counts the lines that match: called with 1 when a line starts to match, and with -1 when it stops. */
export const MatchTally = createContext<(by: number) => void>(() => {});

/** The title of the section a line is in. */
const SectionTitle = createContext("");

/**
 * What the search makes of a line. `texts` are the words searched: the ones the line shows, and any it holds out of
 * sight. The line matches when every word typed is in one of them, or in the title of its section.
 * - `hit`: it matches. It is then counted for its page and its section.
 * - `out`: there is a search, and it does not match: it is to be dimmed.
 * - `mark`: a text of the line, with the words it has marked when the line matches.
 */
export function useLine(texts: readonly (string | false | null | undefined)[]) {
    const words = useContext(SearchWords);
    const title = useContext(SectionTitle);
    const tally = useContext(MatchTally);
    const hit = words.length > 0 && matches([title, ...texts.filter(Boolean)].join("\n"), words);

    useLayoutEffect(() => {
        if (!hit) return;
        tally(1);
        return () => tally(-1);
    }, [hit, tally]);

    const mark = (text: string): ReactNode => (hit ? <Marked name={text} words={words} some/> : text);
    return {hit, out: words.length > 0 && !hit, mark, words: hit ? words : NONE};
}

const NONE: readonly string[] = [];

/** The small words under a line's name. `value` goes before them and is not searched: a path. */
type Small = string | {text: string; tone?: "good" | "warn"; value?: string} | false | null | undefined;

type LineProps = {
    /** The line's own words. */
    name: string;
    /** The small words under them. */
    about?: Small | Small[];
    /** What is drawn before the words. */
    icon?: ReactNode;
    /** What is drawn at the right end: a switch, a button. */
    children?: ReactNode;
};

/** One line of a card: its words, and what it sets. The search finds it by these words. */
export function Line({name, about, icon, children}: LineProps) {
    const smalls = [about].flat().flatMap((small): Exclude<Small, string | false | null | undefined>[] => (
        !small ? [] : typeof small === "string" ? [{text: small}] : [small]
    ));
    const {hit, out, mark} = useLine([name, ...smalls.map((small) => small.text)]);

    return (
        <div className={out ? "set_line set_line--out" : "set_line"} data-hit={hit || undefined}>
            {icon}
            <span className="set_text">
                <span>{mark(name)}</span>
                {smalls.map((small, index) => (
                    <small key={index} className={small.tone && `set_${small.tone}`}>
                        {small.value}{mark(small.text)}
                    </small>
                ))}
            </span>
            {children}
        </div>
    );
}

type SwitchProps = {
    on: boolean;
    /** What it switches, for a screen reader. */
    label: string;
    onChange(on: boolean): void;
};

export function Switch({on, label, onChange}: SwitchProps) {
    return (
        <button className="set_switch" role="switch" aria-checked={on} aria-label={label}
                onClick={() => onChange(!on)}/>
    );
}

type ChoiceProps<T> = {
    /** The choices, in the order to show them. */
    options: {value: T; label: string}[];
    value: T;
    small?: boolean;
    /** What is chosen here, as a tooltip. */
    title?: string;
    onChange(value: T): void;
};

/** A few choices side by side, one of them pressed in. */
export function Choice<T extends string | number | boolean>({options, value, small, title, onChange}: ChoiceProps<T>) {
    return (
        <span className={small ? "set_seg set_seg--small" : "set_seg"} title={title}>
            {options.map((option) => (
                <button key={String(option.value)} aria-pressed={option.value === value}
                        onClick={() => option.value !== value && onChange(option.value)}>
                    {option.label}
                </button>
            ))}
        </span>
    );
}

type SectionProps = {
    title: string;
    /** A few grey words after the title. */
    aside?: string;
    /** What goes at the right end of the heading: a button. */
    tools?: ReactNode;
    /** What the heading is over: a card and its lines. */
    children?: ReactNode;
};

/**
 * A heading, and what is under it. In a search, a title that matches brings all its lines, and a section with no
 * line that matches has its heading dimmed.
 */
export function Section({title, aside, tools, children}: SectionProps) {
    const words = useContext(SearchWords);
    const up = useContext(MatchTally);
    // How many of its lines match.
    const [hits, setHits] = useState(0);
    const tally = useCallback((by: number) => {
        setHits((hits) => hits + by);
        up(by);
    }, [up]);

    return (
        <SectionTitle value={title}>
            <MatchTally value={tally}>
                <div className={words.length > 0 && hits === 0 ? "set_sect set_sect--out" : "set_sect"}>
                    <h3>
                        {hits > 0 ? <Marked name={title} words={words} some/> : title}
                        {aside && <small>{aside}</small>}
                    </h3>
                    {tools}
                </div>
                {children}
            </MatchTally>
        </SectionTitle>
    );
}

/** The page's name, at its top. On macOS it also moves the window, as a title bar would. */
export function Title({children}: {children: string}) {
    return <h2 className="set_title" data-tauri-drag-region>{children}</h2>;
}

/**
 * What is wrong with the settings file, when it cannot be read. It takes the place of what the page would set:
 * nothing can be changed until the file is fixed by hand, or the settings are reset. One button shows where the file
 * is. The other resets, as the one on the Storage page does, after a red line that says what that means.
 */
export function Problem({text, onReset}: {text: string; onReset(): void}) {
    // What a reset does, once Reset settings… was clicked.
    const [warning, setWarning] = useState<string>();

    const ask = () => {
        readStorage().then((storage) => {
            setWarning(storage.files.find((file) => file.file === SETTINGS_FILE)?.warning ?? undefined);
        }, console.error);
    };

    return (
        <div className="set_card set_problem">
            <div className="set_line set_line--note set_line--warn">
                <span className="set_text">
                    {text} Nothing can be changed here until the file is fixed.
                </span>
                <button className="set_btn set_btn--plain" onClick={() => showStorage().catch(console.error)}>
                    Show in {fileManager}
                </button>
                <button className="set_btn" onClick={ask}>Reset settings…</button>
            </div>
            {warning && (
                <div className="set_line set_line--note set_line--danger">
                    <span className="set_text">{warning}</span>
                    <button className="set_btn set_btn--plain" onClick={() => setWarning(undefined)}>Cancel</button>
                    <button className="set_btn set_btn--danger"
                            onClick={() => clearStored(SETTINGS_FILE).then(onReset, console.error)}>
                        Reset
                    </button>
                </div>
            )}
        </div>
    );
}
