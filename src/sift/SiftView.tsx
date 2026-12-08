import {type ReactNode, useCallback, useEffect, useRef, useState} from "react";
import {ChevronDown, ChevronUp} from "lucide-react";

import "./SiftView.scss";
import {
    type Choice, type FiledFile, fileInto, hideFile, hideOlder, type Listing, listFiles, onFolderChanged,
    type Refused, seeFiles, showFile, showFiled, type SiftFile, skipFile, takeFiled, undoFiling, unhideFiles,
    unskipFile,
} from "./api.ts";
import Donut, {type Part} from "./Donut.tsx";
import {colourOf, FileCard, FiledLine, HiddenLine, SkippedLine} from "./FileCard.tsx";
import {useInView} from "./inView.ts";
import {matches} from "../panel/search.ts";
import Shimmer from "../panel/Shimmer.tsx";
import {onLogCleared, onSettingsChanged, openSettings} from "../settings/api.ts";

type Props = {
    /** Whether Sift is the view that shows. */
    active: boolean;
    /** The words of the panel's search. With some, only the files whose name has them all show. */
    words: readonly string[];
    /** What to show in place of the list when no file matches. */
    noMatch: ReactNode;
    /** How many new files wait. */
    onCount(count: number): void;
    /** How many files match the search: new ones, older downloads and hidden ones. */
    onFound(count: number): void;
};

/** A file that was filed while the panel is open. It keeps a line, with Undo, until the panel closes. */
type Filed = FiledFile & {
    /** Whether it was one of the older downloads. */
    older: boolean;
};

/**
 * A new file that was skipped while the panel is open. For the core it is an older download from that moment. Here
 * it keeps a line among the new files, with Undo and Hide, until the panel closes.
 */
type Skipped = {
    name: string;
    arrived: number;
};

/** One line of a list: a file that waits, one that was filed, or one that was skipped. */
type Entry = {key: string; name: string; arrived: number} & (
    | {file: SiftFile; filed?: undefined; skipped?: undefined}
    | {filed: Filed; file?: undefined; skipped?: undefined}
    | {skipped: Skipped; file?: undefined; filed?: undefined}
);

/** Where a note about the button for all the older downloads goes: it is not about one row. */
const SHEET = "sheet";

/** How long the first look may take before the view says that it is looking, in milliseconds. */
const SLOW = 300;

const NO_FILES: SiftFile[] = [];

/** Whether two things are the same file: a later download of the same name is another one. */
const same = (a: {name: string; arrived: number}, b: {name: string; arrived: number}) => (
    a.name === b.name && a.arrived === b.arrived
);

/**
 * Waiting files, filed ones and skipped ones as one list. The waiting files stay in the order the core gives them,
 * newest first. A filed or a skipped one goes back where it was: before the first waiting file that is older.
 */
function entries(files: SiftFile[], filed: Filed[], skipped: Skipped[]): Entry[] {
    const list = files.map((file): Entry => ({key: file.name, name: file.name, arrived: file.arrived, file}));
    const place = (entry: Entry) => {
        const next = list.findIndex((other) => (
            other.arrived < entry.arrived || (other.arrived === entry.arrived && other.name > entry.name)
        ));
        list.splice(next === -1 ? list.length : next, 0, entry);
    };

    for (const done of filed) {
        // The file waits (again): that row is enough. This is so for an instant around a click, while the core has
        // moved the file and the list is not read again yet, and for a file someone put back by hand.
        if (files.some((file) => same(file, done))) continue;
        place({key: `filed-${done.action}`, name: done.name, arrived: done.arrived, filed: done});
    }
    for (const skip of skipped) {
        if (files.some((file) => same(file, skip))) continue;
        place({key: `skipped-${skip.name}`, name: skip.name, arrived: skip.arrived, skipped: skip});
    }
    return list;
}

/**
 * The donut's parts: one per folder that some older downloads name, biggest first, then the files that name no
 * folder, then the hidden ones.
 */
function partsOf(older: SiftFile[], hidden: number): Part[] {
    // By the folder's path: two folders can have the same name.
    const named = new Map<string, {folder: Choice; count: number}>();
    let other = 0;
    for (const file of older) {
        // The folders named in the file's name come first in its choices.
        const first = file.choices[0];
        if (!first?.named) other += 1;
        else named.set(first.path, {folder: first, count: (named.get(first.path)?.count ?? 0) + 1});
    }

    const parts = [...named.values()]
        .sort((a, b) => b.count - a.count || a.folder.name.localeCompare(b.folder.name))
        .map(({folder, count}): Part => ({key: folder.path, label: folder.name, count, colour: colourOf(folder)}));
    if (other) parts.push({key: "other", label: "other", count: other, colour: "var(--part-other)"});
    if (hidden) parts.push({key: "hidden", label: "hidden", count: hidden, colour: "var(--part-hidden)"});
    return parts;
}

export default function SiftView({active, words, noMatch, onCount, onFound}: Props) {
    // `null` until the core has answered once.
    const [listing, setListing] = useState<Listing | null>(null);
    // True once the first look has taken long enough to say so.
    const [slow, setSlow] = useState(false);
    const [filed, setFiled] = useState<Filed[]>([]);
    const [skipped, setSkipped] = useState<Skipped[]>([]);
    // The files whose folder buttons all show, by file name. The others show their first row.
    const [opened, setOpened] = useState<Record<string, boolean>>({});
    // The move under way: which file, into which folder (its path).
    const [busy, setBusy] = useState<{name: string; folder: string}>();
    // What "Hide all" hid, by name, for its Undo. `null` when there is nothing to undo.
    const [hidByAll, setHidByAll] = useState<string[] | null>(null);
    // One plain line under a row when something went wrong, by the row's key.
    const [notes, setNotes] = useState<Record<string, string>>({});
    // The files whose line says that a file of the same name is in the way, each with the folder that has it. Their
    // line offers to keep both.
    const [clashes, setClashes] = useState<Record<string, Choice>>({});
    const [sheetUp, setSheetUp] = useState(false);
    const lastLook = useRef(0);

    /** Asks the core to look at the folders again. */
    const look = useCallback(() => {
        const mine = ++lastLook.current;
        // A file filed from a notification gets its filed line here, as if the panel had filed it.
        takeFiled().then((moves) => {
            if (moves.length > 0) setFiled((filed) => [...filed, ...moves.map((move) => ({...move, older: false}))]);
        }, console.error);
        return listFiles()
            .catch((error: unknown): Listing => ({state: "stuck", message: String(error), hint: "", inSettings: false}))
            .then((answer) => {
                // An answer that comes back after a later look was asked for is out of date.
                if (mine === lastLook.current) setListing(answer);
            });
    }, []);

    // Sift looks when the panel opens and each time this view shows or stops showing, after each action below, when
    // a setting changes (Sift has taken it already), and when the core says that the watched folder changed. That
    // last one also counts while the other view shows, so the number next to Sift's name is right.
    useEffect(() => {
        void look();
    }, [active, look]);
    useEffect(() => onSettingsChanged(() => void look()), [look]);
    useEffect(() => onFolderChanged(() => void look()), [look]);
    // With the log cleared, a filed line has no move left to undo. The files stay where they went.
    useEffect(() => onLogCleared(() => setFiled([])), []);

    // A folder kept in the cloud can take a while the first time.
    useEffect(() => {
        const timer = setTimeout(() => setSlow(true), SLOW);
        return () => clearTimeout(timer);
    }, []);

    const ready = listing?.state === "ready" ? listing : undefined;
    const fresh = ready?.fresh ?? NO_FILES;
    // A file skipped just now is an older download for the core already. Until the panel closes, its line among the
    // new files stands for it.
    const older = (ready?.older ?? NO_FILES).filter((file) => !skipped.some((skip) => same(file, skip)));
    const hidden = ready?.hidden ?? [];

    useEffect(() => onCount(fresh.length), [fresh.length, onCount]);

    // During a search, every file of the tab whose name matches is in one list: the new files, then the older
    // downloads, then the hidden ones. The summary and its sheet are away until the search ends. A line is searched
    // by the name it shows.
    const searching = words.length > 0;
    const matching = (list: Entry[]) => (
        searching ? list.filter((entry) => matches(entry.filed?.renamed ?? entry.name, words)) : list
    );
    const freshLines = matching(entries(fresh, filed.filter((done) => !done.older), skipped));
    const olderLines = matching(entries(older, filed.filter((done) => done.older), []));
    const hiddenLines = searching ? hidden.filter(({name}) => matches(name, words)) : hidden;
    const found = freshLines.length + olderLines.length + hiddenLines.length;
    useEffect(() => onFound(found), [found, onFound]);

    // A model is asked about a file when its card is in view. The page only says which cards show, all of them in
    // one call: the core knows what was asked, keeps the line, and says "look again" at each answer.
    const cards = useRef<SiftFile[]>(NO_FILES);
    const said = useRef("");
    const {watch, again} = useInView(useCallback((inView: ReadonlySet<string>) => {
        const wanted = cards.current.filter((file) => inView.has(file.name) && (file.ask || file.asking));
        const names = wanted.map((file) => file.name);
        // Said again when a card in view is newly worth asking about, and when a card that waits has left.
        if (names.join("\n") === said.current && !wanted.some((file) => file.ask)) return;
        said.current = names.join("\n");
        seeFiles(names).catch(console.error);
    }, []));
    useEffect(() => {
        cards.current = [...(ready?.fresh ?? NO_FILES), ...(ready?.older ?? NO_FILES)];
        again();
    }, [ready, again]);

    // With nothing left in it, the sheet goes down by itself.
    const inSheet = older.length + hidden.length + filed.filter((done) => done.older).length;
    useEffect(() => {
        if (inSheet === 0) setSheetUp(false);
    }, [inSheet]);

    /** Writes the line under a row, or takes it away with `null`. Either way it no longer offers to keep both. */
    const note = (key: string, text: string | null) => {
        setClashes((clashes) => {
            if (!(key in clashes)) return clashes;
            const next = {...clashes};
            delete next[key];
            return next;
        });
        setNotes((notes) => {
            const next = {...notes};
            if (text === null) delete next[key];
            else next[key] = text;
            return next;
        });
    };
    /**
     * After an action: says what went wrong if anything did, then looks at the folders again. The promise it gives
     * says whether the action worked, once the list is read again.
     */
    const settle = (key: string, action: Promise<unknown>) => (
        action.then(() => {
            note(key, null);
            return true;
        }, (error: unknown) => {
            note(key, String(error));
            return false;
        }).then((worked) => look().then(() => worked))
    );
    const forget = (skip: Skipped) => setSkipped((skipped) => skipped.filter((other) => !same(other, skip)));

    const file = ({name}: SiftFile, folder: Choice, wasOlder: boolean, keepBoth = false) => {
        setBusy({name, folder: folder.path});
        let inTheWay = false;
        const moving = fileInto(name, folder.path, keepBoth).then((done) => {
            setFiled((filed) => [...filed, {...done, older: wasOlder}]);
        }, (refused: Refused) => {
            inTheWay = refused.inTheWay;
            // The line for the card.
            throw refused.message;
        });
        void settle(name, moving).then(() => {
            // After the line is written: writing it takes the offer away.
            if (inTheWay) setClashes((clashes) => ({...clashes, [name]: folder}));
            setBusy(undefined);
        });
    };
    const undo = (done: Filed) => {
        // The filed line goes only once the list is read again, so that the row never blinks away in between.
        void settle(`filed-${done.action}`, undoFiling(done.action)).then((worked) => {
            if (worked) setFiled((filed) => filed.filter((other) => other.action !== done.action));
        });
    };
    const skip = ({name, arrived}: SiftFile) => {
        void settle(name, skipFile(name).then(() => setSkipped((skipped) => [...skipped, {name, arrived}])));
    };
    const unskip = (skip: Skipped) => {
        void settle(`skipped-${skip.name}`, unskipFile(skip.name)).then((worked) => worked && forget(skip));
    };
    /** Hides a file just skipped: its line among the new files goes, and it is with the hidden ones. */
    const hideSkipped = (skip: Skipped) => {
        void settle(`skipped-${skip.name}`, hideFile(skip.name)).then((worked) => worked && forget(skip));
    };
    const hideAll = () => void settle(SHEET, hideOlder().then(setHidByAll));
    const undoHideAll = (names: string[]) => {
        void settle(SHEET, unhideFiles(names)).then((worked) => worked && setHidByAll(null));
    };

    if (!listing) {
        return (
            <section className="sift" hidden={!active} aria-label="Sift">
                {slow && <p className="sift_wait"><Shimmer>Looking for new files</Shimmer></p>}
            </section>
        );
    }

    if (listing.state === "stuck") {
        return (
            <section className="sift" hidden={!active} aria-label="Sift">
                <div className="sift_stuck">
                    <p>{listing.message}</p>
                    {listing.hint && <p className="sift_hint">{listing.hint}</p>}
                    {listing.inSettings && (
                        <button className="sift_chip" onClick={() => openSettings("sift").catch(console.error)}>
                            Open Settings
                        </button>
                    )}
                </div>
            </section>
        );
    }

    const rows = (lines: Entry[], olderOnes: boolean) => (
        lines.map((entry) => {
            if (entry.filed) {
                const done = entry.filed;
                return (
                    <FiledLine key={entry.key} name={done.renamed ?? done.name} words={words} folder={done.folder}
                               note={notes[entry.key]} onUndo={() => undo(done)}
                               onShow={() => showFiled(done.action).catch((error: unknown) => note(entry.key, String(error)))}/>
                );
            }
            if (entry.skipped) {
                const skip = entry.skipped;
                return (
                    <SkippedLine key={entry.key} name={skip.name} words={words} note={notes[entry.key]}
                                 onUndo={() => unskip(skip)} onHide={() => hideSkipped(skip)}/>
                );
            }
            const waiting = entry.file;
            const clash = clashes[entry.name];
            return (
                <FileCard key={entry.key} file={waiting} words={words} older={olderOnes}
                          open={opened[entry.name] ?? false} note={notes[entry.key]}
                          busy={busy?.name === entry.name ? busy.folder : undefined} watch={watch}
                          onOpen={(open) => setOpened((opened) => ({...opened, [entry.name]: open}))}
                          onFile={(folder) => file(waiting, folder, olderOnes)}
                          onKeepBoth={clash && (() => file(waiting, clash, olderOnes, true))}
                          onAside={() => (olderOnes ? void settle(entry.name, hideFile(entry.name)) : skip(waiting))}
                          onShow={() => showFile(entry.name).catch((error: unknown) => note(entry.name, String(error)))}/>
            );
        })
    );
    const freshRows = rows(freshLines, false);
    const hiddenRows = hiddenLines.map(({name}) => (
        <HiddenLine key={`hidden-${name}`} name={name} words={words} note={notes[`hidden-${name}`]}
                    onShow={() => void settle(`hidden-${name}`, unhideFiles([name]))}/>
    ));
    // The sheet is down while a search lasts, and as it was after.
    const up = sheetUp && inSheet > 0 && !searching;
    // Everything the sheet lists that is still in the watched folder.
    const total = older.length + hidden.length;
    const parts = partsOf(older, hidden.length);

    return (
        <section className={up ? "sift sift--sheet-up" : "sift"} hidden={!active} aria-label="Sift">
            <div className="sift_front">
                <div className="sift_front_inner">
                    {searching ? (
                        <ul className="sift_list sift_list--all">
                            {found === 0 && <li>{noMatch}</li>}
                            {freshRows}
                            {olderLines.length > 0 && (
                                <li className="sift_divider">Older downloads · {olderLines.length}</li>
                            )}
                            {rows(olderLines, true)}
                            {hiddenRows.length > 0 && <li className="sift_divider">Hidden · {hiddenRows.length}</li>}
                            {hiddenRows}
                        </ul>
                    ) : (
                        <ul className="sift_list">
                            {freshRows.length > 0 ? freshRows : <li className="sift_empty">Nothing new to sort</li>}
                        </ul>
                    )}

                    {/* The older downloads, as a summary: how many there are, and how many name each folder. The
                        whole strip is the button that pulls them up. */}
                    {total > 0 && !searching && (
                        <button className="sift_strip" onClick={() => setSheetUp(true)}
                                title="Show the older downloads">
                            <Donut parts={parts}/>
                            <span className="sift_sum">
                                <span className="sift_sum_top">
                                    <span>Older downloads</span>
                                    <ChevronUp size={14} aria-hidden/>
                                </span>
                                <span className="sift_legend">
                                    {parts.map((part) => (
                                        <span key={part.key}>
                                            <span className="sift_dot" style={{background: part.colour}}/>
                                            <b>{part.count}</b> {part.label}
                                        </span>
                                    ))}
                                </span>
                            </span>
                        </button>
                    )}
                </div>
            </div>

            {/* Not drawn during a search: its files are in the list above then, and a card is drawn once. */}
            {!searching && <div className="sift_sheet">
                <div className="sift_sheet_head">
                    <span className="sift_sheet_title">Older downloads · {total}</span>
                    {/* Once clicked it is its own Undo, until the panel closes. */}
                    {hidByAll ? (
                        <button className="sift_chip sift_chip--plain" onClick={() => undoHideAll(hidByAll)}
                                title="Show again the files that Hide all hid">
                            Undo
                        </button>
                    ) : older.length > 0 && (
                        <button className="sift_chip sift_chip--plain" onClick={hideAll}
                                title="Hide them all for a while (the files stay where they are)">
                            Hide all
                        </button>
                    )}
                    <button className="panel_button" onClick={() => setSheetUp(false)} aria-label="Close"
                            title="Close">
                        <ChevronDown size={14} aria-hidden/>
                    </button>
                </div>
                {notes[SHEET] && <p className="sift_note sift_note--sheet">{notes[SHEET]}</p>}
                <ul className="sift_list">
                    {rows(olderLines, true)}
                    {hidden.length > 0 && <li className="sift_divider">Hidden · {hidden.length}</li>}
                    {hiddenRows}
                </ul>
            </div>}
        </section>
    );
}
