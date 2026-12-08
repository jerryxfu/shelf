import {type ReactNode, useCallback, useEffect, useRef, useState} from "react";
import {getCurrentWebview} from "@tauri-apps/api/webview";
import {ExternalLink, Inbox, Layers, Pencil, Plus, Search, X} from "lucide-react";

import "./ShelfView.scss";
import {
    addOpen, addPaths, foldGroup, frontApp, keepAsGroup, listShelf, moveItem, moveToNewGroup, onFrontChanged,
    openGroup, openItem, removeGroup, removeItem, renameGroup, restoreGroup, type Shelf, type ShelfGroup,
    type ShelfItem, showItem,
} from "./api.ts";
import {isDraggingOut} from "./dragOut.ts";
import {groupAt} from "./dropTarget.ts";
import Group from "./Group.tsx";
import Menu, {type Entry} from "./Menu.tsx";
import NameField from "./NameField.tsx";
import Row from "./Row.tsx";
import {onPointerCame} from "../panel/api.ts";
import {matches} from "../panel/search.ts";
import {fileManager} from "../platform.ts";

type Props = {
    /** Whether the shelf is the view that shows. It takes dropped files either way. */
    active: boolean;
    /** The words of the panel's search. With some, only the rows whose name has them all show. */
    words: readonly string[];
    /** What to show in place of the list when no row matches. */
    noMatch: ReactNode;
    /** How many files are on the shelf with no group: the ones still to do something with. */
    onCount(count: number): void;
    /** How many rows match the search, in a group or not. */
    onFound(count: number): void;
    /** Files from another app are held over the panel, where a drop gives them no group. Or no longer. */
    onReceiving(receiving: boolean): void;
    /** Files were dropped on the panel and put on the shelf. */
    onDropped(): void;
};

/** The menu that shows: a row's or a group's, by id, and the button it hangs from. */
type OpenMenu = {of: "row" | "group"; id: number; anchor: HTMLElement};

const EMPTY: Shelf = {items: [], groups: []};

/** What says where a file dropped with no group lands, on a shelf that has groups. */
const DROP_HERE = "Drop files here (ungrouped)";

/** The size of the icons in a menu and on the quiet lines. */
const ICON = 13;

export default function ShelfView({active, words, noMatch, onCount, onFound, onReceiving, onDropped}: Props) {
    const [shelf, setShelf] = useState(EMPTY);
    // Whether the line under the rows with no group is the field their group's name is typed into.
    const [keeping, setKeeping] = useState(false);
    // The group whose name is being typed. `fresh` is a group just made of one row: its field starts empty.
    const [naming, setNaming] = useState<{id: number; fresh: boolean}>();
    // One menu at a time.
    const [menu, setMenu] = useState<OpenMenu>();
    // The group removed last, for the line with Undo. The line lasts until the panel closes, as Sift's do.
    const [removed, setRemoved] = useState<{id: number; name: string}>();
    // One orange line at the bottom: what did not open, or what the button could not add.
    const [trouble, setTrouble] = useState<string>();
    // One plain line at the bottom: what the button has to say when it added nothing.
    const [note, setNote] = useState<string>();
    // The Office app in front, by its name: the button at the bottom offers the files open in it. `null` for any
    // other app.
    const [front, setFront] = useState<string | null>(null);
    // Whether that app is being asked. The first time, macOS has a question for the person in between.
    const [asking, setAsking] = useState(false);
    // Where files from another app are held: over a group's card (its id), or anywhere else on the panel ("none"),
    // where a drop gives them no group. Nothing while no file is held.
    const [held, setHeld] = useState<number | "none">();
    // Whether the list is scrolled away from its top: the rows with no group may then be out of sight.
    const [scrolled, setScrolled] = useState(false);
    const list = useRef<HTMLUListElement>(null);
    // How wide the list's scroll bar is, where the system keeps it in sight: 0 where it only shows while scrolling.
    const [bar, setBar] = useState(0);
    // Whether the shelf shows and has groups: files held with no group then light a place in the list, and the
    // outline goes around the list. Kept in a ref too, for the drag and drop listener, which is set up once.
    const framed = active && shelf.groups.length > 0;
    const framedNow = useRef(framed);
    useEffect(() => {
        framedNow.current = framed;
    }, [framed]);

    const refresh = useCallback(() => {
        listShelf().then(setShelf, console.error);
    }, []);
    const closeMenu = useCallback(() => setMenu(undefined), []);

    useEffect(() => {
        // Files dragged from Finder or another app. Tauri gives their paths, which a page's own drop event does not.
        const listening = getCurrentWebview().onDragDropEvent(({payload}) => {
            if (isDraggingOut()) return;

            if (payload.type === "leave") {
                setHeld(undefined);
                onReceiving(false);
                return;
            }
            // The card under the pointer takes the files. Anywhere else, they get no group.
            const group = groupAt(payload.position);
            if (payload.type === "drop") {
                setHeld(undefined);
                onReceiving(false);
                setTrouble(undefined);
                setNote(undefined);
                addPaths(payload.paths, group).then((shelf) => {
                    setShelf(shelf);
                    onDropped();
                }, console.error);
            } else {
                // A menu would be in the way of the cards.
                setMenu(undefined);
                setHeld(group ?? "none");
                setBar(list.current ? list.current.offsetWidth - list.current.clientWidth : 0);
                // The panel's own outline is for "no group", where the list has none of its own to show: a shelf
                // with no group, or the other view. Over a card, the card has the outline.
                onReceiving(group === null && !framedNow.current);
            }
        });
        return () => {
            listening.then((stop) => stop());
        };
    }, [onReceiving, onDropped]);

    const loose = shelf.items;
    useEffect(() => onCount(loose.length), [loose.length, onCount]);
    // With no row left to keep, the field goes: it must not come back by itself with the next file.
    useEffect(() => {
        if (loose.length === 0) setKeeping(false);
    }, [loose.length]);

    // The files are looked at when the panel opens, each time the tab changes, and each time the pointer comes
    // over the shelf: a file that was renamed or moved since says so, and one that is back is a plain row again.
    useEffect(refresh, [active, refresh]);
    useEffect(() => onPointerCame(refresh), [refresh]);

    // Which app is in front is asked when the panel opens, and each time the core says another app came there.
    // A click in the panel does not bring Shelf to the front, so the app is still the one in front at the click.
    useEffect(() => {
        const look = () => frontApp().then(setFront, console.error);
        void look();
        return onFrontChanged(() => {
            // What the button said was about the app that was in front.
            setNote(undefined);
            void look();
        });
    }, []);

    /** Takes the core's answer to a change. The orange line was about the shelf as it was before. */
    const change = (answer: Promise<Shelf>) => {
        setTrouble(undefined);
        setNote(undefined);
        answer.then(setShelf, console.error);
    };
    /** Something did not open: says why at the bottom, and looks again, since a file may be gone. */
    const opening = (answer: Promise<void>) => {
        setTrouble(undefined);
        setNote(undefined);
        answer.catch((error: unknown) => {
            setTrouble(String(error));
            refresh();
        });
    };

    /** The button at the bottom: asks the app in front for its open files, and puts them on the shelf. */
    const addAllOpen = (from: string) => {
        setTrouble(undefined);
        setNote(undefined);
        setAsking(true);
        addOpen(from).then(({shelf, note, trouble}) => {
            setShelf(shelf);
            setNote(note ?? undefined);
            setTrouble(trouble ?? undefined);
        }, (error: unknown) => setTrouble(String(error))).finally(() => setAsking(false));
    };

    const toggleMenu = (of: OpenMenu["of"], id: number, anchor: HTMLElement) => {
        setMenu((menu) => (menu?.of === of && menu.id === id ? undefined : {of, id, anchor}));
    };

    /** What a row's menu offers. `home` is the group the row is in. */
    const rowEntries = (item: ShelfItem, home?: ShelfGroup): Entry[] => [
        {label: "Open", icon: <ExternalLink size={ICON} aria-hidden/>, disabled: item.missing,
            onPick: () => opening(openItem(item.id))},
        {label: `Show in ${fileManager}`, icon: <Search size={ICON} aria-hidden/>, disabled: item.missing,
            onPick: () => opening(showItem(item.id))},
        "divider",
        {heading: "Move to"},
        ...shelf.groups.filter((group) => group !== home).map((group): Entry => ({
            label: group.name, icon: <Layers size={ICON} aria-hidden/>,
            onPick: () => change(moveItem(item.id, group.id)),
        })),
        ...(home ? [{label: "No group", icon: <Inbox size={ICON} aria-hidden/>,
            onPick: () => change(moveItem(item.id, null))}] : []),
        {label: "New group…", icon: <Plus size={ICON} aria-hidden/>, onPick: () => {
            setTrouble(undefined);
            // The group is made at once, as "New group", and its name is then asked for.
            moveToNewGroup(item.id).then(({shelf, group}) => {
                setShelf(shelf);
                setNaming({id: group, fresh: true});
            }, console.error);
        }},
    ];

    const groupEntries = (group: ShelfGroup): Entry[] => [
        {label: "Rename", icon: <Pencil size={ICON} aria-hidden/>,
            onPick: () => setNaming({id: group.id, fresh: false})},
        {label: "Remove the group", icon: <X size={ICON} aria-hidden/>, title: "The files stay where they are",
            onPick: () => {
                change(removeGroup(group.id));
                setRemoved({id: group.id, name: group.name});
            }},
    ];

    /** The entries of the menu that shows, if what it is about is still on the shelf. */
    const entriesOf = (menu: OpenMenu): Entry[] | undefined => {
        if (menu.of === "group") {
            const group = shelf.groups.find((group) => group.id === menu.id);
            return group && groupEntries(group);
        }
        const item = loose.find((item) => item.id === menu.id);
        if (item) return rowEntries(item);
        for (const group of shelf.groups) {
            const item = group.items.find((item) => item.id === menu.id);
            if (item) return rowEntries(item, group);
        }
        return undefined;
    };
    const entries = menu && entriesOf(menu);

    // During a search, what does not match is hidden: rows, and the groups with no row that matches.
    const searching = words.length > 0;
    const matching = (items: ShelfItem[]) => (searching ? items.filter((item) => matches(item.name, words)) : items);
    const shownLoose = matching(loose);
    const shownGroups = shelf.groups.map((group) => ({group, rows: matching(group.items)}))
        .filter(({rows}) => !searching || rows.length > 0);
    const found = shownLoose.length + shownGroups.reduce((sum, {rows}) => sum + rows.length, 0);
    useEffect(() => onFound(found), [found, onFound]);
    const noneFound = searching && found === 0;

    const row = (item: ShelfItem) => (
        <Row key={item.id} item={item} words={words} menuOpen={menu?.of === "row" && menu.id === item.id} onMoved={refresh}
             onOpen={() => opening(openItem(item.id))}
             onMenu={(button) => toggleMenu("row", item.id, button)}
             onRemove={() => change(removeItem(item.id))}/>
    );

    const nothing = loose.length === 0 && shelf.groups.length === 0;
    // The list is not drawn then: when it is back, it is at its top.
    useEffect(() => {
        if (nothing || noneFound) setScrolled(false);
    }, [nothing, noneFound]);
    // Files are held where a drop gives them no group, on a shelf that has groups: an outline goes around the
    // list, and the place they would land at lights up in it. With no group, the panel's own outline says it all.
    const landing = held === "none" && framed;
    // One place lights up at a time: what is at the top of the list, or the pinned strip once the list is scrolled.
    const landingAtTop = landing && !scrolled;

    return (
        <section className="shelf" hidden={!active} aria-label="Shelf" onPointerEnter={refresh}>
            {noneFound ? noMatch : nothing ? (
                <div className="shelf_empty">
                    <Inbox size={28} strokeWidth={1.5} aria-hidden/>
                    <p>Drop files here</p>
                </div>
            ) : (
                <div className="shelf_body">
                    <ul className="shelf_list" ref={list}
                        onScroll={(event) => setScrolled(event.currentTarget.scrollTop > 0)}>
                        {/* With the list scrolled, the rows with no group may be out of sight. While files are held,
                            a strip says where to drop them with no group. It is pinned to the top of the list and
                            takes no room, so nothing moves. At the top of the list it is not there: what is in
                            sight is the place, and lights up. */}
                        {held !== undefined && scrolled && shelf.groups.length > 0 && (
                            <li className="shelf_pin">
                                <div className={landing ? "shelf_land shelf_land--on" : "shelf_land"}>{DROP_HERE}</div>
                            </li>
                        )}

                        {/* The rows with no group, where a dropped file lands. With none: a strip that says where.
                            During a search only the rows that match are there, with no strip and no line under
                            them: the line would make a group of rows that are out of sight. */}
                        {loose.length === 0 ? !searching && (
                            <li className={landingAtTop ? "shelf_drop shelf_drop--on" : "shelf_drop"}>{DROP_HERE}</li>
                        ) : shownLoose.length > 0 && (
                            <li className={landingAtTop ? "shelf_loose shelf_loose--on" : "shelf_loose"}>
                                <ul>
                                    {shownLoose.map(row)}
                                    {searching ? null : keeping ? (
                                        <li className="shelf_keep">
                                            <Layers size={ICON} aria-hidden/>
                                            <NameField name="" onDrop={() => setKeeping(false)}
                                                       onKeep={(name) => {
                                                           setKeeping(false);
                                                           // An empty name makes no group.
                                                           if (name) change(keepAsGroup(name));
                                                       }}/>
                                        </li>
                                    ) : (
                                        <li>
                                            <button className="shelf_keep" onClick={() => setKeeping(true)}>
                                                <Layers size={ICON} aria-hidden/>
                                                {loose.length === 1
                                                    ? "Keep this as a group…"
                                                    : `Keep these ${loose.length} as a group…`}
                                            </button>
                                        </li>
                                    )}
                                </ul>
                            </li>
                        )}

                        {shownGroups.map(({group, rows}) => (
                            <Group key={group.id} group={group} found={searching ? rows.length : undefined}
                                   receiving={held === group.id}
                                   naming={naming?.id === group.id ? (naming.fresh ? "new" : "name") : undefined}
                                   menuOpen={menu?.of === "group" && menu.id === group.id}
                                   onFold={() => change(foldGroup(group.id, !group.folded))}
                                   onOpenAll={() => opening(openGroup(group.id))}
                                   onMenu={(button) => toggleMenu("group", group.id, button)}
                                   onNamed={(name) => {
                                       setNaming(undefined);
                                       if (name) change(renameGroup(group.id, name));
                                   }}>
                                {rows.map(row)}
                            </Group>
                        ))}
                    </ul>
                    {/* The outline for "no group". It goes around the list and stops before the scroll bar, so
                        that what lights up in the list is as far from it on the left, on the right and at the
                        top. */}
                    {landing && <div className="shelf_frame" style={{right: bar}}/>}
                </div>
            )}

            {removed && (
                <p className="shelf_say">
                    <span>Removed {removed.name}.</span>
                    <button className="shelf_word" onClick={() => {
                        change(restoreGroup(removed.id));
                        setRemoved(undefined);
                    }}>
                        Undo
                    </button>
                    <button className="panel_button" onClick={() => setRemoved(undefined)} aria-label="Close"
                            title="Close">
                        <X size={ICON} aria-hidden/>
                    </button>
                </p>
            )}
            {trouble && (
                <p className="shelf_say shelf_say--warn">
                    <span>{trouble}</span>
                    <button className="panel_button" onClick={() => setTrouble(undefined)} aria-label="Close"
                            title="Close">
                        <X size={ICON} aria-hidden/>
                    </button>
                </p>
            )}

            {note && (
                <p className="shelf_say">
                    <span>{note}</span>
                    <button className="panel_button" onClick={() => setNote(undefined)} aria-label="Close"
                            title="Close">
                        <X size={ICON} aria-hidden/>
                    </button>
                </p>
            )}

            {/* Only while PowerPoint, Word or Excel is the app in front. The app is asked at the click. */}
            {front && (
                <div className="shelf_foot">
                    <button className="shelf_add" disabled={asking} onClick={() => addAllOpen(front)}
                            title={`Puts every file open in ${front} on the shelf, but for those that are there already`}>
                        <Plus size={ICON} aria-hidden/>
                        Add all open in {front}
                    </button>
                </div>
            )}

            {menu && entries && <Menu anchor={menu.anchor} entries={entries} onClose={closeMenu}/>}
        </section>
    );
}
