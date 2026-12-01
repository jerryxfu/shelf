import {type ComponentType, useCallback, useEffect, useState} from "react";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {HardDrive, ListFilter, type LucideProps, SlidersHorizontal, Sparkle} from "lucide-react";

import "./Settings.scss";
import {type General, onPageAsked, type PageId, pagesToLookAt, readGeneral} from "./api.ts";
import GeneralPage from "./GeneralPage.tsx";
import StoragePage from "./StoragePage.tsx";
import AiSettings from "../ai/AiSettings.tsx";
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
 */
export default function Settings() {
    const [page, setPage] = useState<PageId>(firstPage);
    // `null` until the core has answered once.
    const [general, setGeneral] = useState<General | null>(null);
    // The pages with an orange dot next to their name.
    const [toLookAt, setToLookAt] = useState<PageId[]>([]);
    // Counts the times the window came to the front. A page reads its part again when it changes.
    const [looks, setLooks] = useState(0);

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

    return (
        <div className="settings">
            <nav className="set_side">
                {/* On macOS the three round buttons are here. The space around them moves the window. */}
                <div className="set_lights" data-tauri-drag-region/>
                {PAGES.map(({id, name, Icon}) => (
                    <button key={id} className={isOff(id) ? "set_nav set_nav--off" : "set_nav"}
                            aria-current={id === page ? "page" : undefined} onClick={() => show(id)}>
                        <Icon size={15} aria-hidden/>
                        <span className="set_nav_name">{name}</span>
                        {isOff(id) && <small>off</small>}
                        {toLookAt.includes(id) && (
                            <i className="set_dot" role="img" aria-label="Needs a look"
                               title="Something here needs a look"/>
                        )}
                    </button>
                ))}
            </nav>

            <main className="set_page">
                {page === "general" && general && <GeneralPage general={general} onChanged={changed}/>}
                {page === "sift" && <SiftSettings looks={looks} onChanged={refresh}/>}
                {page === "ai" && <AiSettings looks={looks}/>}
                {page === "storage" && <StoragePage looks={looks} onChanged={refresh}/>}
            </main>
        </div>
    );
}
