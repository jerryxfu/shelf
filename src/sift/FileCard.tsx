import {type CSSProperties, useEffect, useLayoutEffect, useRef, useState} from "react";
import {ArrowRight, Check, ChevronDown, EyeOff, LoaderCircle, Search, Sparkle, X} from "lucide-react";

import {type Choice, previewOf, type SiftFile} from "./api.ts";
import type {Watch} from "./inView.ts";
import {formatSize, kindOf} from "../format.ts";
import Preview from "../panel/Preview.tsx";
import {Marked} from "../panel/Search.tsx";
import {fileManager} from "../platform.ts";

/** How many colours the folders share (--folder-0 and on, in index.scss). */
const COLOURS = 8;

/** A folder's colour: by its place in the list of all the folders. After the last colour comes the first again. */
export function colourOf(folder: Choice): string {
    return `var(--folder-${folder.place % COLOURS})`;
}

/** When a file arrived, in short: the time for today, the day otherwise, with the year when it is another one. */
function whenOf(arrived: number): string {
    if (!arrived) return "";
    const then = new Date(arrived);
    const now = new Date();
    if (then.toDateString() === now.toDateString()) {
        return then.toLocaleTimeString(undefined, {hour: "numeric", minute: "2-digit"});
    }
    const sameYear = then.getFullYear() === now.getFullYear();
    return then.toLocaleDateString(undefined, {day: "numeric", month: "short", year: sameYear ? undefined : "numeric"});
}

type CardProps = {
    file: SiftFile;
    /** The words of the search: the parts of the name that match them are marked. */
    words: readonly string[];
    /** Whether this is an older download. A new file can be skipped, an older one hidden. */
    older: boolean;
    /** Whether every row of folder buttons shows, and not only the first. */
    open: boolean;
    /** The folder the file is being moved into, by its path, while the move is under way. */
    busy?: string;
    /** One plain line under the card: what went wrong. */
    note?: string;
    /** Follows whether the card is in view: a model is asked about a file when its card shows. */
    watch: Watch;
    onOpen(open: boolean): void;
    onFile(folder: Choice): void;
    /** There when the line says that a file of the same name is in the way: moves this one next to it. */
    onKeepBoth?(): void;
    /** Skip, or Hide for an older download. */
    onAside(): void;
    onShow(): void;
};

/** A file that waits: its picture, its name, what it is, and the folders it can go to. */
export function FileCard({
    file, words, older, open, busy, note, watch, onOpen, onFile, onKeepBoth, onAside, onShow,
}: CardProps) {
    const card = useRef<HTMLLIElement>(null);
    useEffect(() => (card.current ? watch(card.current, file.name) : undefined), [watch, file.name]);
    const meta = [kindOf(file.name), formatSize(file.size), whenOf(file.arrived)].filter(Boolean).join(" · ");
    // The folders as they are drawn. When a model answers, its folder moves to the front: not under the pointer,
    // where a click was about to land on another folder. The new order waits until the pointer has left the card.
    const [choices, setChoices] = useState(file.choices);
    const pointerOver = useRef(false);
    useEffect(() => {
        setChoices((drawn) => (pointerOver.current && !sameOrder(drawn, file.choices) ? drawn : file.choices));
    }, [file.choices]);
    const pointer = (over: boolean) => {
        pointerOver.current = over;
        if (!over) setChoices(file.choices);
    };

    return (
        <li ref={card}>
            <div className="sift_card" onPointerEnter={() => pointer(true)} onPointerLeave={() => pointer(false)}>
                <div className="sift_head">
                    {/* The moment it arrived, with the name, tells this file from a later one of the same name. */}
                    <Preview id={`sift/${file.arrived}/${file.name}`}
                             ask={(scale) => previewOf(file.name, scale)}/>
                    <span className="sift_text">
                        <span className="sift_name" title={file.path}><Marked name={file.name} words={words}/></span>
                        <span className="sift_meta">
                            {meta}
                            {file.asking && (
                                <span className="sift_asking" role="img" aria-label="Asking the model"
                                      title="Asking the model">
                                    <Sparkle size={10} aria-hidden/>
                                </span>
                            )}
                        </span>
                    </span>
                    {older ? (
                        <button className="panel_button" onClick={onAside} aria-label={`Hide ${file.name}`}
                                title="Hide for a while (the file stays where it is)">
                            <EyeOff size={13} aria-hidden/>
                        </button>
                    ) : (
                        <button className="panel_button" onClick={onAside} aria-label={`Skip ${file.name}`}
                                title="Skip for now (the file stays where it is)">
                            <X size={13} aria-hidden/>
                        </button>
                    )}
                    <button className="panel_button" onClick={onShow}
                            aria-label={`Show ${file.name} in ${fileManager}`} title={`Show in ${fileManager}`}>
                        <Search size={13} aria-hidden/>
                    </button>
                </div>
                <Folders name={file.name} choices={choices} open={open} busy={busy} onOpen={onOpen}
                         onFile={onFile}/>
            </div>
            {note && (
                <p className="sift_note">
                    {note}
                    {onKeepBoth && (
                        <button className="sift_chip sift_chip--plain" onClick={onKeepBoth}
                                title="Move it anyway, with a number added to its name">
                            Keep both
                        </button>
                    )}
                </p>
            )}
        </li>
    );
}

/** Whether two lists offer the same folders in the same order. */
function sameOrder(a: Choice[], b: Choice[]): boolean {
    return a.length === b.length && a.every((folder, index) => folder.path === b[index]?.path);
}

/** What a folder's button says when the pointer rests on it. For a model's guess, the model's reason comes first. */
function tipOf(folder: Choice): string {
    const move = `Move to ${folder.path}`;
    if (!folder.model) return move;
    return `${folder.model.sure ? "The model" : "The model, not sure"}: ${folder.model.reason}\n${move}`;
}

type FoldersProps = {
    /** The file's name, for the labels a screen reader says. */
    name: string;
    choices: Choice[];
    open: boolean;
    busy?: string;
    onOpen(open: boolean): void;
    onFile(folder: Choice): void;
};

/**
 * The folder buttons, best guess first. A folder the file's name names has its dot, tinted and ringed. A folder a
 * model guessed has a sparkle in the dot's place: tinted and ringed when the model is sure. Only the first row shows. The button at its end says how many more there
 * are, and unfolds them.
 */
function Folders({name, choices, open, busy, onOpen, onFile}: FoldersProps) {
    const row = useRef<HTMLDivElement>(null);
    // How many buttons are in the rows under the first.
    const [under, setUnder] = useState(0);

    // Counted on the page as it is laid out: which buttons fit in the first row depends on their names.
    useLayoutEffect(() => {
        const buttons = [...(row.current?.children ?? [])] as HTMLElement[];
        const top = buttons[0]?.offsetTop ?? 0;
        setUnder(buttons.filter((button) => button.offsetTop > top).length);
    }, [choices]);

    return (
        <div className={open ? "sift_folders sift_folders--open" : "sift_folders"}>
            <div className="sift_chips" ref={row}>
                {choices.map((folder) => (
                    <button key={folder.path}
                            className={folder.named || folder.model?.sure ? "sift_chip sift_chip--named" : "sift_chip"}
                            style={{"--folder": colourOf(folder)} as CSSProperties}
                            onClick={() => onFile(folder)} title={tipOf(folder)}>
                        {busy === folder.path
                            ? <LoaderCircle className="sift_busy spinning" size={11} strokeWidth={2.5} aria-hidden/>
                            : folder.model
                                ? <Sparkle className="sift_spark" size={11} aria-label="The model's guess"/>
                                : <span className="sift_dot"/>}
                        {folder.name}
                    </button>
                ))}
            </div>
            {under > 0 && (
                <button className="sift_unfold" onClick={() => onOpen(!open)} aria-expanded={open}
                        aria-label={`${open ? "Show fewer" : "Show all the"} folders for ${name}`}
                        title={open ? "Show fewer folders" : "Show all the folders"}>
                    {!open && `+${under}`}
                    <ChevronDown size={13} aria-hidden/>
                </button>
            )}
        </div>
    );
}

type LineProps = {
    name: string;
    /** The words of the search, as for a card. */
    words: readonly string[];
    /** One plain line under this one: what went wrong. */
    note?: string;
};

/** A filed file: where it went, Undo, and a way to see it there. It keeps this line until the panel closes. */
export function FiledLine({name, words, folder, note, onUndo, onShow}: LineProps & {
    /** The folder it went to. */
    folder: Choice;
    onUndo(): void;
    onShow(): void;
}) {
    return (
        <li>
            <div className="sift_line sift_line--filed">
                <Check className="sift_ok" size={15} aria-hidden/>
                <span className="sift_name" title={name}><Marked name={name} words={words}/></span>
                <ArrowRight size={13} aria-hidden/>
                <span className="sift_to" title={folder.path}>
                    <span className="sift_dot" style={{background: colourOf(folder)}}/>
                    {folder.name}
                </span>
                <button className="sift_chip sift_chip--plain" onClick={onUndo}>Undo</button>
                <button className="panel_button" onClick={onShow} aria-label={`Show ${name} in ${fileManager}`}
                        title={`Show in ${fileManager}, in ${folder.name}`}>
                    <Search size={13} aria-hidden/>
                </button>
            </div>
            {note && <p className="sift_note">{note}</p>}
        </li>
    );
}

/**
 * A file that was just skipped. It keeps this line until the panel closes, then it is with the older downloads.
 * Undo is last, at the right end, where the Skip button was: a double click on Skip undoes the skip, and does not
 * hide.
 */
export function SkippedLine({name, words, note, onUndo, onHide}: LineProps & {onUndo(): void; onHide(): void}) {
    return (
        <li>
            <div className="sift_line">
                <span className="sift_why">Skipped</span>
                <span className="sift_name" title={name}><Marked name={name} words={words}/></span>
                <button className="sift_chip sift_chip--plain" onClick={onHide}
                        title="Hide for a while (the file stays where it is)">
                    Hide
                </button>
                <button className="sift_chip sift_chip--plain" onClick={onUndo}>Undo</button>
            </div>
            {note && <p className="sift_note">{note}</p>}
        </li>
    );
}

/** A hidden file. Show puts it back with the older downloads. */
export function HiddenLine({name, words, note, onShow}: LineProps & {onShow(): void}) {
    return (
        <li>
            <div className="sift_line">
                <span className="sift_name" title={name}><Marked name={name} words={words}/></span>
                <button className="sift_chip sift_chip--plain" onClick={onShow}
                        title="Put it back with the older downloads">
                    Show
                </button>
            </div>
            {note && <p className="sift_note">{note}</p>}
        </li>
    );
}
