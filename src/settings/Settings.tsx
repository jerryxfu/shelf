import {type ComponentType, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState} from "react";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {HardDrive, ListFilter, type LucideProps, SlidersHorizontal, Sparkle} from "lucide-react";

import "./Settings.scss";
import {type General, onPageAsked, type PageId, pagesToLookAt, readGeneral} from "./api.ts";
import {MatchTally, SearchWords, Title} from "./controls.tsx";
import GeneralPage from "./GeneralPage.tsx";
import StoragePage from "./StoragePage.tsx";
import AiSettings from "../ai/AiSettings.tsx";
import {SearchBar} from "../panel/Search.tsx";
import {wordsOf} from "../panel/search.ts";
import SiftSettings from "../sift/SiftSettings.tsx";

const PAGES: {id: PageId; name: string; Icon: ComponentType<LucideProps>}[] = [
    {id: "general", name: "General", Icon: SlidersHorizontal},
    {id: "sift", name: "Sift", Icon: ListFilter},
    {id: "ai", name: "AI", Icon: Sparkle},
    {id: "storage", name: "Storage", Icon: HardDrive},
];

const isPage = (id: unknown): id is PageId => PAGES.some((page) => page.id === id);

/** Where the page that showed last is kept, so that the window opens on it again. */
const SHOWN = "shelf.settings.page";

/** The page to open on: the one the core asked for when it made the window, or else the one that showed last. */
function firstPage(): PageId {
    const asked = (window as {__SHELF_SETTINGS_PAGE__?: unknown}).__SHELF_SETTINGS_PAGE__;
    if (isPage(asked)) return asked;
    const last = localStorage.getItem(SHOWN);
    return isPage(last) ? last : "general";
}

/**
 * The settings window: a sidebar with its pages, and the page that shows. There is no Save button: each change is
 * kept at once. Every page reads its part again each time the window comes to the front, so what it shows is never
 * behind the disk.
 *
 * The bar at the top of the sidebar searches the lines of every page. The pages keep their layout: a line that does
 * not match is dimmed. While there is a search, or the caret is in the bar, the pages that do not show are drawn
 * too, out of sight, so that their lines are counted: a line is known to the search by being drawn (controls.tsx).
 */
export default function Settings() {
    const [page, setPage] = useState<PageId>(firstPage);
    // `null` until the core has answered once.
    const [general, setGeneral] = useState<General | null>(null);
    // The pages with an orange dot next to their name.
    const [toLookAt, setToLookAt] = useState<PageId[]>([]);
    // Counts the times the window came to the front. A page reads its part again when it changes.
    const [looks, setLooks] = useState(0);
    // What is in the search bar. It is gone with the window.
    const [typed, setTyped] = useState("");
    const words = useMemo(() => wordsOf(typed), [typed]);
    const searching = words.length > 0;
    // Whether the caret is in the bar. The other pages are drawn from then on, so that they have read their part
    // by the first letter.
    const [inBar, setInBar] = useState(false);
    // How many lines of each page match. The lines count themselves as they are drawn, and `counted` draws the
    // sidebar again.
    const counts = useRef<Record<string, number>>({});
    const [, counted] = useState(0);
    // Whether the search may still change the page: from a letter typed until a page is clicked.
    const roams = useRef(false);

    /** Reads again what the sidebar and the General page show: the modules, the theme, the pages that need a look. */
    const refresh = useCallback(() => {
        readGeneral().then(setGeneral, console.error);
        pagesToLookAt().then(setToLookAt, console.error);
    }, []);
    const show = useCallback((id: PageId) => {
        setPage(id);
        localStorage.setItem(SHOWN, id);
        refresh();
    }, [refresh]);

    useEffect(() => {
        refresh();
        const focus = getCurrentWindow().onFocusChanged(({payload: focused}) => {
            if (!focused) return;
            refresh();
            setLooks((looks) => looks + 1);
        });
        const asked = onPageAsked((id) => isPage(id) && show(id));
        return () => {
            void focus.then((stop) => stop());
            asked();
        };
    }, [refresh, show]);

    const changed = useCallback((next: General) => {
        setGeneral(next);
        pagesToLookAt().then(setToLookAt, console.error);
    }, []);

    const isOff = (id: string) => general?.modules.some((module) => module.id === id && !module.on) ?? false;

    // One for each page, the same at every draw.
    const tallies = useMemo(() => new Map(PAGES.map(({id}) => [id, (by: number) => {
        counts.current[id] = (counts.current[id] ?? 0) + by;
        counted((times) => times + 1);
    }])), []);
    const matchesOn = (id: PageId) => (searching ? counts.current[id] ?? 0 : 0);
    const none = searching && PAGES.every(({id}) => matchesOn(id) === 0);

    const search = useCallback((typed: string) => {
        setTyped(typed);
        roams.current = true;
    }, []);

    // After each draw, when the lines have counted themselves: the window goes to the first page with a match when
    // the page that shows has none.
    useLayoutEffect(() => {
        if (!searching || !roams.current || matchesOn(page) > 0) return;
        const first = PAGES.find(({id}) => matchesOn(id) > 0);
        if (first) show(first.id);
    });
    // A new search, or another page: the first line that matches comes into sight.
    useLayoutEffect(() => {
        if (searching) document.querySelector(".set_pane:not([hidden]) [data-hit]")?.scrollIntoView({block: "nearest"});
    }, [searching, typed, page]);

    const pane = (id: PageId) => {
        switch (id) {
            case "general": return general && <GeneralPage general={general} onChanged={changed}/>;
            case "sift": return <SiftSettings looks={looks} onChanged={refresh}/>;
            case "ai": return <AiSettings looks={looks}/>;
            case "storage": return <StoragePage looks={looks} onChanged={refresh}/>;
        }
    };

    return (
        <div className="settings">
            <nav className="set_side">
                {/* On macOS the three round buttons are here. The space around them moves the window. */}
                <div className="set_lights" data-tauri-drag-region/>
                <div onFocus={() => setInBar(true)} onBlur={() => setInBar(false)}>
                    <SearchBar typed={typed} onType={search} own/>
                </div>
                {PAGES.map(({id, name, Icon}) => (
                    <button key={id} aria-current={id === page ? "page" : undefined}
                            className={"set_nav" + (isOff(id) ? " set_nav--off" : "")
                                + (searching && matchesOn(id) === 0 ? " set_nav--none" : "")}
                            onClick={() => {
                                roams.current = false;
                                show(id);
                            }}>
                        <Icon size={15} aria-hidden/>
                        <span className="set_nav_name">{name}</span>
                        {matchesOn(id) > 0 && <small>({matchesOn(id)})</small>}
                        {isOff(id) && <small>off</small>}
                        {toLookAt.includes(id) && (
                            <i className="set_dot" role="img" aria-label="Needs a look"
                               title="Something here needs a look"/>
                        )}
                    </button>
                ))}
            </nav>

            <main className={searching ? "set_page set_page--searching" : "set_page"}>
                <SearchWords value={words}>
                    {PAGES.map(({id}) => (id === page || searching || inBar) && (
                        <div key={id} className="set_pane" hidden={id !== page || none}>
                            <MatchTally value={tallies.get(id)!}>{pane(id)}</MatchTally>
                        </div>
                    ))}
                </SearchWords>
                {none && (
                    <>
                        <Title>{PAGES.find(({id}) => id === page)?.name ?? ""}</Title>
                        <p className="set_none">No match in the settings.</p>
                    </>
                )}
            </main>
        </div>
    );
}
