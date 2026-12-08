import {useCallback, useEffect, useMemo, useState} from "react";
import {Settings, X} from "lucide-react";

import "./Panel.scss";
import {askedTab, hidePanel, type RunningModule, runningModules} from "./api.ts";
import {NoMatch, SearchBar} from "./Search.tsx";
import {wordsOf} from "./search.ts";
import {onSettingsChanged, onTabAsked, openSettings, type PageId, pagesToLookAt} from "../settings/api.ts";
import ShelfView from "../shelf/ShelfView.tsx";
import SiftView from "../sift/SiftView.tsx";

/** The modules that have a view here, by their id in the core. One the page does not know is left out. */
const VIEWS = ["shelf", "sift"];

/** Where the tab chosen last is kept, so that the panel opens on it again. */
const CHOSEN = "shelf.tab";

/**
 * The panel's frame: the header, and under it the view of each module that runs. With two modules the header has
 * a tab for each. With one it has that module's name, and nothing of the other exists. Between the two, the search
 * bar: one search for every view.
 */
export default function Panel() {
    // `null` until the core has said which modules run.
    const [modules, setModules] = useState<RunningModule[] | null>(null);
    const [chosen, setChosen] = useState(() => localStorage.getItem(CHOSEN));
    // The number next to each module's name: the files on the shelf, the new files in Sift.
    const [counts, setCounts] = useState<Record<string, number>>({});
    // What is in the search bar. It stays when the tab changes, and goes with the page when the panel is hidden: a
    // panel that opens on a search typed earlier would hide the file that just arrived.
    const [typed, setTyped] = useState("");
    const words = useMemo(() => wordsOf(typed), [typed]);
    const searching = words.length > 0;
    // How many files each view has that match the search. While it lasts, these are the numbers in the header.
    const [found, setFound] = useState<Record<string, number>>({});
    // True while files from another app are held over the panel, at a place where a drop gives them no group. Over
    // a group's card, the card has the outline.
    const [receiving, setReceiving] = useState(false);
    // The pages of the settings window that need a look. The gear then has an orange dot, and opens on the first.
    const [toLookAt, setToLookAt] = useState<PageId[]>([]);

    useEffect(() => {
        runningModules().then((running) => setModules(running.filter((module) => VIEWS.includes(module.id))),
            console.error);

        const look = () => pagesToLookAt().then(setToLookAt, console.error);
        void look();
        return onSettingsChanged(() => void look());
    }, []);

    const choose = useCallback((id: string) => {
        setChosen(id);
        localStorage.setItem(CHOSEN, id);
    }, []);
    // A tab that was asked for comes before the one used last: as the panel opens, and while it is open.
    useEffect(() => {
        const take = () => askedTab().then((tab) => tab && choose(tab), console.error);
        void take();
        return onTabAsked(() => void take());
    }, [choose]);
    const setCount = useCallback((id: string, count: number) => {
        setCounts((counts) => (counts[id] === count ? counts : {...counts, [id]: count}));
    }, []);
    const countShelf = useCallback((count: number) => setCount("shelf", count), [setCount]);
    const countSift = useCallback((count: number) => setCount("sift", count), [setCount]);
    const showShelf = useCallback(() => choose("shelf"), [choose]);
    const setFoundIn = useCallback((id: string, count: number) => {
        setFound((found) => (found[id] === count ? found : {...found, [id]: count}));
    }, []);
    const foundShelf = useCallback((count: number) => setFoundIn("shelf", count), [setFoundIn]);
    const foundSift = useCallback((count: number) => setFoundIn("sift", count), [setFoundIn]);

    const runs = (id: string) => modules?.some((module) => module.id === id) ?? false;
    // The view that shows: the one chosen last if its module still runs, the first one otherwise.
    const shown = runs(chosen ?? "") ? chosen : modules?.[0]?.id;
    const only = modules?.length === 1 ? modules[0] : undefined;
    // The number next to a module's name: during a search, its matches, in grey, and a zero is said.
    const count = (module: RunningModule, moves = false) => (searching
        ? <Count of={found[module.id] ?? 0} zero moves={moves}/>
        : <Count of={counts[module.id]} moves={moves} waiting={module.id === "sift"}/>);
    // What the view that shows says when nothing in it matches, with how many match in the other one.
    const other = modules?.find((module) => module.id !== shown && (found[module.id] ?? 0) > 0);
    const noMatch = <NoMatch tabs={!only} elsewhere={other && `${found[other.id]} on ${other.name}.`}/>;

    return (
        <main className={receiving ? "panel panel--receiving" : "panel"}>
            {/* The header moves the window when dragged. */}
            <header className="panel_header" data-tauri-drag-region>
                {only && <>
                    <h1 className="panel_title" data-tauri-drag-region>{only.name}</h1>
                    {count(only, true)}
                </>}
                {modules && !only && (
                    <div className="panel_tabs" role="tablist" data-tauri-drag-region>
                        {modules.map((module) => (
                            <button key={module.id} className="panel_tab" role="tab"
                                    aria-selected={module.id === shown} onClick={() => choose(module.id)}>
                                <span className="panel_tab_name" data-name={module.name}>{module.name}</span>
                                {count(module)}
                            </button>
                        ))}
                    </div>
                )}
                <button className="panel_button panel_gear"
                        onClick={() => openSettings(toLookAt[0]).catch(console.error)}
                        aria-label="Settings"
                        title={toLookAt.length > 0 ? "Settings. Something there needs a look." : "Settings"}>
                    <Settings size={14} aria-hidden/>
                    {toLookAt.length > 0 && <i className="panel_badge"/>}
                </button>
                <button className="panel_button" onClick={() => hidePanel().catch(console.error)}
                        aria-label="Hide the panel" title="Hide">
                    <X size={14} aria-hidden/>
                </button>
            </header>

            <SearchBar typed={typed} onType={setTyped}/>

            {/* Each view stays in the page while the other shows, so it keeps what it holds: its list, what is
                folded. The shelf also takes the files dropped on the panel whichever view shows. */}
            {runs("shelf") && <ShelfView active={shown === "shelf"} words={words} noMatch={noMatch}
                                         onCount={countShelf} onFound={foundShelf} onReceiving={setReceiving}
                                         onDropped={showShelf}/>}
            {runs("sift") && <SiftView active={shown === "sift"} words={words} noMatch={noMatch}
                                       onCount={countSift} onFound={foundSift}/>}
        </main>
    );
}

/**
 * The number next to a module's name. Nothing at zero, unless `zero` says to write it. `moves` makes it part of what moves the window when
 * dragged, like the header around it. Inside a tab it must not be: a press on it is a click on the tab. `waiting`
 * is for files that wait for a decision, as Sift's new files do: the number is then in the accent colour.
 */
function Count({of, zero = false, moves = false, waiting = false}: {
    of: number | undefined;
    zero?: boolean;
    moves?: boolean;
    waiting?: boolean;
}) {
    if (!of && !(zero && of === 0)) return null;
    return (
        <span className={waiting ? "panel_count panel_count--waiting" : "panel_count"}
              data-tauri-drag-region={moves || undefined}>
            {of}
        </span>
    );
}
