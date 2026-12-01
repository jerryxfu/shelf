import {type PointerEvent, useCallback, useEffect, useLayoutEffect, useRef, useState} from "react";
import {getCurrentWebview} from "@tauri-apps/api/webview";
import {Folder, Plus, TriangleAlert} from "lucide-react";

import "./SiftSettings.scss";
import {
    addFolders, type FolderCard as Card, readSetup, saveFolders, setAutoMove, setHideDays, setNotify, setWatched,
    type SiftSetup,
} from "./api.ts";
import FolderCard from "./FolderCard.tsx";
import {isMac} from "../platform.ts";
import {pickFolder} from "../settings/api.ts";
import {Choice, Problem, Section, Switch, Title} from "../settings/controls.tsx";

type Props = {
    /** Changes each time the window comes to the front: the settings and the folders are read again. */
    looks: number;
    /** The page was read again, or something was changed: the dot in the sidebar may have to come or go. */
    onChanged(): void;
};

/** How long a hidden file can stay hidden, in days. 0 is for good. */
const HIDE = [
    {value: 30, label: "1 month"},
    {value: 90, label: "3 months"},
    {value: 180, label: "6 months"},
    {value: 0, label: "Never"},
];

/** A place a folder can be dropped on: the list, to add it, or the watched folder, to become it. */
type Zone = "list" | "watched";

/**
 * The place of each card's first button among all the buttons, in the list's order: a card gives the folders found
 * inside it, or itself, and none when it has a problem. A button's colour goes by its place, as in the panel.
 */
function placesOf(cards: Card[]): {places: number[]; buttons: number} {
    let buttons = 0;
    const places = cards.map((card) => {
        const place = buttons;
        if (card.problem === null) buttons += card.inside ? card.found.length : 1;
        return place;
    });
    return {places, buttons};
}

/** How long a card takes to slide to its place, in milliseconds. */
const SLIDE = 160;

/** Slides a card to its place from where it is drawn now, unless the system asks for less motion. */
function slide(card: HTMLElement, from: string) {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    card.animate([{transform: from}, {transform: "none"}], {duration: SLIDE, easing: "ease-out"});
}

/**
 * Each card of the list, with its top in the window and its height as the list lays them out. A card that is
 * drawn somewhere else for a moment, held or sliding, still counts where the list has it.
 */
function laidOut(list: HTMLElement | null) {
    if (!list) return [];
    const top = list.getBoundingClientRect().top - list.offsetTop;
    return [...list.querySelectorAll<HTMLElement>("[data-card]")].map((card) => (
        {card, top: top + card.offsetTop, height: card.offsetHeight}
    ));
}

/**
 * Sift's page of the settings window: the folders it files into, the folder it watches, and how long a hidden file
 * stays hidden.
 */
export default function SiftSettings({looks, onChanged}: Props) {
    // `null` until the core has answered once.
    const [setup, setSetup] = useState<SiftSetup | null>(null);
    // One plain line when something could not be done.
    const [note, setNote] = useState<string>();
    // The folder found inside another whose keywords show: its card's path, and its name.
    const [opened, setOpened] = useState<{path: string; name: string}>();
    // The card that is being dragged, by its path.
    const [held, setHeld] = useState<string>();
    // The place a folder from another app is held over.
    const [over, setOver] = useState<Zone>();
    const list = useRef<HTMLUListElement>(null);
    // The cards as they are now, for the handlers that outlive a draw.
    const cards = useRef<Card[]>([]);
    cards.current = setup?.cards ?? [];
    // The drag of a card: how far under the card's top the pointer took it, and where the pointer is now.
    const drag = useRef({offset: 0, y: 0});
    // Where each card was in the list at the last draw, by its path, and their order.
    const drawn = useRef({tops: new Map<string, number>(), order: ""});

    const read = useCallback(() => {
        readSetup().then(setSetup, (error: unknown) => setNote(String(error))).finally(onChanged);
    }, [onChanged]);
    useEffect(read, [read, looks]);

    /** After a change: shows the page as the core has it now, or says what went wrong and reads it again. */
    const settle = useCallback((change: Promise<SiftSetup>) => {
        change.then((next) => {
            setNote(undefined);
            setSetup(next);
            onChanged();
        }, (error: unknown) => {
            setNote(String(error));
            read();
        });
    }, [read, onChanged]);

    /** Shows the list as it will be at once, and saves it. */
    const save = useCallback((next: Card[]) => {
        setSetup((setup) => setup && {...setup, cards: next});
        settle(saveFolders(next));
    }, [settle]);

    // A folder dragged from Finder or another app. Tauri gives its path, which a page's own drop event does not.
    useEffect(() => {
        // Where the pointer is, as the page counts: macOS gives points, Windows gives the screen's own pixels.
        const zoneAt = ({x, y}: {x: number; y: number}): Zone | undefined => {
            const ratio = isMac ? 1 : window.devicePixelRatio;
            const under = document.elementFromPoint(x / ratio, y / ratio);
            const zone = under?.closest<HTMLElement>("[data-drop]")?.dataset.drop;
            return zone === "list" || zone === "watched" ? zone : undefined;
        };
        const listening = getCurrentWebview().onDragDropEvent(({payload}) => {
            if (payload.type === "enter" || payload.type === "over") {
                setOver(zoneAt(payload.position));
                return;
            }
            setOver(undefined);
            if (payload.type !== "drop") return;
            const zone = zoneAt(payload.position);
            const [first] = payload.paths;
            if (zone === "list") settle(addFolders(payload.paths));
            else if (zone === "watched" && first) settle(setWatched(first));
        });
        return () => void listening.then((stop) => stop());
    }, [settle]);

    /** Draws the held card under the pointer, without leaving the list. */
    const follow = useCallback((path: string) => {
        const boxes = laidOut(list.current);
        const box = boxes[cards.current.findIndex((card) => card.path === path)];
        const first = boxes[0];
        const last = boxes[boxes.length - 1];
        if (!box || !first || !last) return;
        const top = Math.min(Math.max(drag.current.y - drag.current.offset, first.top), last.top + last.height - box.height);
        box.card.style.transform = `translateY(${top - box.top}px)`;
    }, []);

    // After each draw: a card whose place in the list changed slides there, and the held card stays under the
    // pointer.
    useLayoutEffect(() => {
        const order = cards.current.map((card) => card.path).join("\n");
        const changed = drawn.current.order !== "" && drawn.current.order !== order;
        const tops = new Map<string, number>();
        laidOut(list.current).forEach(({card}, index) => {
            const path = cards.current[index]?.path;
            if (path === undefined) return;
            const before = drawn.current.tops.get(path);
            tops.set(path, card.offsetTop);
            if (changed && path !== held && before !== undefined && before !== card.offsetTop) {
                slide(card, `translateY(${before - card.offsetTop}px)`);
            }
        });
        drawn.current = {tops, order};
        if (held !== undefined) follow(held);
    });

    // Dragging a card by its handle. The card follows the pointer. It changes place with its neighbour once the
    // pointer is past the middle of that neighbour, so cards of different heights do not flip back and forth. The
    // order is saved when it is let go.
    useEffect(() => {
        if (held === undefined) return;
        const before = cards.current;

        const move = (event: globalThis.PointerEvent) => {
            drag.current.y = event.clientY;
            const now = cards.current;
            const boxes = laidOut(list.current);
            const at = now.findIndex((card) => card.path === held);
            const middle = (index: number) => {
                const box = boxes[index];
                return box ? box.top + box.height / 2 : undefined;
            };
            const above = middle(at - 1);
            const below = middle(at + 1);
            let to = at;
            if (above !== undefined && event.clientY < above) to = at - 1;
            else if (below !== undefined && event.clientY > below) to = at + 1;
            if (at === -1 || to === at) {
                follow(held);
                return;
            }

            const next = [...now];
            next.splice(to, 0, ...next.splice(at, 1));
            cards.current = next;
            setSetup((setup) => setup && {...setup, cards: next});
        };
        const letGo = () => {
            // The card slides from where the pointer left it to its place in the list.
            const card = laidOut(list.current)[cards.current.findIndex((card) => card.path === held)]?.card;
            if (card) {
                const from = card.style.transform;
                card.style.transform = "";
                if (from) slide(card, from);
            }
            setHeld(undefined);
            if (cards.current.some((card, index) => card !== before[index])) save(cards.current);
        };

        document.body.classList.add("dragging");
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", letGo);
        window.addEventListener("pointercancel", letGo);
        return () => {
            document.body.classList.remove("dragging");
            window.removeEventListener("pointermove", move);
            window.removeEventListener("pointerup", letGo);
            window.removeEventListener("pointercancel", letGo);
        };
    }, [held, save, follow]);

    if (!setup) {
        return (
            <>
                <Title>Sift</Title>
                {note && <p className="set_note">{note}</p>}
            </>
        );
    }

    // With settings that cannot be read there is nothing true to show, and nothing can be kept.
    if (setup.problem !== null) {
        return (
            <>
                <Title>Sift</Title>
                <Problem text={setup.problem} onReset={read}/>
            </>
        );
    }

    const {places, buttons} = placesOf(setup.cards);
    const {watched} = setup;

    const change = (index: number, card: Card) => save(setup.cards.map((other, at) => (at === index ? card : other)));
    const move = (index: number, by: number) => {
        const next = [...setup.cards];
        next.splice(index + by, 0, ...next.splice(index, 1));
        save(next);
    };
    const grab = (card: Card) => (event: PointerEvent) => {
        // No text gets selected on the way.
        event.preventDefault();
        const top = event.currentTarget.closest("[data-card]")?.getBoundingClientRect().top ?? event.clientY;
        drag.current = {offset: event.clientY - top, y: event.clientY};
        setHeld(card.path);
    };
    /** Asks for a folder with the system's picker, then does something with it. */
    const pick = (then: (folder: string) => Promise<SiftSetup>) => {
        pickFolder().then((folder) => folder !== null && settle(then(folder)),
            (error: unknown) => setNote(String(error)));
    };

    return (
        <>
            <Title>Sift</Title>
            <Section title="Folders" aside={`${buttons} destination${buttons === 1 ? "" : "s"}`}>
                <button className="set_btn" onClick={() => pick((folder) => addFolders([folder]))}>
                    <Plus size={12} aria-hidden/>
                    Add folder…
                </button>
            </Section>
            <ul className={over === "list" ? "folder_list set_drop--over" : "folder_list"} ref={list}
                data-drop="list">
                {setup.cards.length === 0 && <li className="folder_empty">No folder yet. Drag one here or use Add folder…</li>}
                {setup.cards.map((card, index) => (
                    <FolderCard key={card.path} card={card} place={places[index] ?? 0} first={index === 0}
                                last={index === setup.cards.length - 1} held={held === card.path}
                                opened={opened?.path === card.path ? opened.name : undefined}
                                onChange={(next) => change(index, next)} onMove={(by) => move(index, by)}
                                onRemove={() => save(setup.cards.filter((_, at) => at !== index))}
                                onOpen={(name) => setOpened(name === undefined ? undefined : {path: card.path, name})}
                                onGrab={setup.cards.length > 1 ? grab(card) : undefined}/>
                ))}
            </ul>
            {note && <p className="set_note">{note}</p>}
            <p className="set_hint">
                A file with a keyword in its name is offered that folder first.
            </p>

            <Section title="Watched folder"/>
            <div className={over === "watched" ? "set_card set_drop--over" : "set_card"} data-drop="watched">
                <div className="set_line">
                    <span className={watched.problem ? "folder_icon folder_icon--warn" : "folder_icon"}>
                        {watched.problem ? <TriangleAlert size={17} aria-hidden/> : <Folder size={17} aria-hidden/>}
                    </span>
                    <span className="set_text">
                        <span>{watched.name}</span>
                        {watched.problem
                            ? <small className="set_warn">{watched.path}. {watched.problem}</small>
                            : <small>{watched.path}. New files that arrive here show in Sift.</small>}
                    </span>
                    {watched.chosen && (
                        <button className="set_btn set_btn--plain" onClick={() => settle(setWatched(null))}>
                            Use Downloads
                        </button>
                    )}
                    <button className="set_btn" onClick={() => pick(setWatched)}>Choose…</button>
                </div>
            </div>

            {/* Only where Shelf posts notifications: on macOS, so far. */}
            {isMac && (
                <>
                    <Section title="Notifications"/>
                    <div className="set_card">
                        <div className="set_line">
                            <span className="set_text">
                                <span>Notify me when a download has a guess</span>
                                <small>A notification with a Move button.</small>
                            </span>
                            <Switch on={setup.notify} label="Notify me when a download has a guess"
                                    onChange={(on) => settle(setNotify(on))}/>
                        </div>
                        {/* Only with the notification: it is what says where the file went. */}
                        {setup.notify && (
                            <div className="set_line">
                                <span className="set_text">
                                    <span>Move the download when the guess is sure</span>
                                    <small>The notification then has an Undo button.</small>
                                </span>
                                <Switch on={setup.autoMove} label="Move the download when the guess is sure"
                                        onChange={(on) => settle(setAutoMove(on))}/>
                            </div>
                        )}
                        {setup.notify && setup.mayNotify === "denied" && (
                            <div className="set_line set_line--note set_line--warn">
                                <span className="set_text">
                                    Shelf does not have permission to send notifications. Allow it in System
                                    Settings, under Notifications.
                                </span>
                            </div>
                        )}
                        {setup.notify && setup.mayNotify === "unavailable" && (
                            <div className="set_line set_line--note">
                                <span className="set_text">This build cannot send them. Only the built app can.</span>
                            </div>
                        )}
                    </div>
                </>
            )}

            <Section title="Hidden files"/>
            <div className="set_card">
                <div className="set_line">
                    <span className="set_text"><span>Show again after</span></span>
                    <Choice options={HIDE} value={setup.hideDays}
                            onChange={(days) => settle(setHideDays(days))}/>
                </div>
            </div>
        </>
    );
}
