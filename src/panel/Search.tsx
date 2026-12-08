import {type CSSProperties, useEffect, useRef} from "react";
import {Search, X} from "lucide-react";

import {piecesOf} from "./search.ts";

/** How many colours the words share (--word-0 and on, in index.scss). After the last comes the first again. */
const COLOURS = 3;

/** Whether something is a field of its own that is typed in, such as the one for a group's name. */
const isField = (target: EventTarget | null) => (
    target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement
);

type BarProps = {
    /** What is in the bar. */
    typed: string;
    onType(typed: string): void;
    /**
     * As in the settings window, whose pages have fields of their own: the bar only takes keys while the caret is
     * in it, and keeps the caret after Escape. It is also drawn a little smaller there.
     */
    own?: boolean;
};

/**
 * The search bar, under the panel's header. Once the panel has the keyboard, which a click anywhere in it gives, a
 * letter typed goes into the bar, clicked or not. Escape empties the bar and takes the caret out. A field that is
 * being typed in keeps its own keys.
 */
export function SearchBar({typed, onType, own}: BarProps) {
    const field = useRef<HTMLInputElement>(null);

    useEffect(() => {
        const onKey = (event: KeyboardEvent) => {
            const input = field.current;
            // A menu that closed on this Escape has said so (Menu.tsx).
            if (!input || event.defaultPrevented) return;
            const inBar = event.target === input;
            if (!inBar && (own || isField(event.target))) return;
            if (event.key === "Escape") {
                onType("");
                if (!own) input.blur();
                return;
            }
            if (inBar || event.metaKey || event.ctrlKey) return;
            // A key that writes something, or the first half of an accent. Not a space before any letter: on a
            // button, it is a click.
            const writes = (event.key.length === 1 && (event.key !== " " || input.value !== ""))
                || event.key === "Dead";
            const erases = event.key === "Backspace" && input.value !== "";
            if (!writes && !erases) return;
            // The caret goes to the end of the bar, and the key then does there what it does in any field.
            input.focus();
            input.setSelectionRange(input.value.length, input.value.length);
        };
        // The keyboard went to another app: the caret leaves the bar. What was typed stays.
        const onAway = () => field.current?.blur();

        window.addEventListener("keydown", onKey);
        window.addEventListener("blur", onAway);
        return () => {
            window.removeEventListener("keydown", onKey);
            window.removeEventListener("blur", onAway);
        };
    }, [onType, own]);

    return (
        <div className={own ? "panel_search panel_search--small" : "panel_search"}
             onClick={() => field.current?.focus()}>
            <Search size={own ? 12 : 13} aria-hidden/>
            <input ref={field} value={typed} placeholder="Search" aria-label="Search" spellCheck={false}
                   autoComplete="off" autoCorrect="off" autoCapitalize="off"
                   onChange={(event) => onType(event.target.value)}/>
            {/* Pressing it does not take the caret out of the bar. */}
            {typed && (
                <button className="panel_button" onMouseDown={(event) => event.preventDefault()}
                        onClick={() => onType("")} aria-label="Empty the search" title="Empty the search (Esc)">
                    <X size={own ? 11 : 12} aria-hidden/>
                </button>
            )}
        </div>
    );
}

/**
 * A file's name, with each part that matches a word of the search marked in that word's colour. Here a colour says
 * which word matched, not a folder. With `some`, the name need not have every word: the ones it has are marked.
 */
export function Marked({name, words, some}: {name: string; words: readonly string[]; some?: boolean}) {
    if (words.length === 0) return name;
    return (piecesOf(name, words, some) ?? [{text: name}]).map(({text, word}, index) => (
        word === undefined ? text : (
            <mark key={index} className="panel_mark"
                  style={{"--word": `var(--word-${word % COLOURS})`} as CSSProperties}>
                {text}
            </mark>
        )
    ));
}

/**
 * What a view shows in place of its list when the search finds nothing in it. `elsewhere` is how many there are
 * on the other tab, as "2 on Sift.", when there are some.
 */
export function NoMatch({tabs, elsewhere}: {tabs: boolean; elsewhere?: string}) {
    return (
        <div className="panel_none">
            {tabs ? "No match on this tab." : "No match."}
            {elsewhere && <small>{elsewhere}</small>}
        </div>
    );
}
