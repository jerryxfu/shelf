import {type CSSProperties, type PointerEvent, useRef, useState} from "react";
import {ChevronDown, ChevronUp, Folder, Folders, GripVertical, TriangleAlert, X} from "lucide-react";

import type {FolderCard as Card, FoundFolder} from "./api.ts";
import {Choice} from "../settings/controls.tsx";

/** How many colours the folders share (--folder-0 and on, in index.scss), as in the panel. */
const COLOURS = 8;

/** The colour of a button, by its place among all the buttons. */
const colour = (place: number) => ({"--folder": `var(--folder-${place % COLOURS})`}) as CSSProperties;

const KINDS = [
    {value: false, label: "This folder"},
    {value: true, label: "Folders inside"},
];

const ABOUT_KEYWORDS = "A file with this word in its name is offered this folder first";

type Props = {
    card: Card;
    /** The place of its first button among all the buttons. Not used when the card has a problem. */
    place: number;
    first: boolean;
    last: boolean;
    /** Whether this card is the one being dragged. */
    held: boolean;
    /** The folder found inside it whose keywords show, by name. */
    opened?: string;
    /** The card with something changed in it. */
    onChange(card: Card): void;
    /** One place up (-1) or down (1). */
    onMove(by: number): void;
    onRemove(): void;
    onOpen(name: string | undefined): void;
    /** The handle was pressed: the drag starts. Left out when there is nothing to change places with. */
    onGrab?(event: PointerEvent): void;
};

/**
 * One line of the list of folders. A folder by itself has a name for its button and keywords. A folder of folders
 * shows the buttons it gives, as the panel will draw them. A click on one opens its keywords under it.
 */
export default function FolderCard({card, place, first, last, held, opened, onChange, onMove, onRemove, onOpen, onGrab}: Props) {
    const gone = card.problem !== null;
    const open = card.inside ? card.found.find((found) => found.name === opened) : undefined;
    const Icon = gone ? TriangleAlert : card.inside ? Folders : Folder;

    const setFound = (name: string, keywords: string[]) => onChange({
        ...card,
        found: card.found.map((found) => (found.name === name ? {...found, keywords} : found)),
    });

    let className = "folder_card set_card";
    if (gone) className += " folder_card--gone";
    if (held) className += " folder_card--held";

    return (
        <li className={className} data-card>
            <div className="folder_head">
                <span className="folder_icon" style={gone || card.inside ? undefined : colour(place)}>
                    <Icon size={17} aria-hidden/>
                </span>
                <span className="folder_text">
                    {card.inside
                        ? <span className="folder_name">{card.ownName}</span>
                        : <NameField name={card.name} ownName={card.ownName}
                                     onChange={(name) => onChange({...card, name})}/>}
                    {/* A long path keeps its end, which is the part that says something. The mark keeps the
                        first "/" or "~" on the left. */}
                    <span className="folder_path" title={card.path}>&lrm;{card.path}</span>
                </span>
                <Choice small options={KINDS} value={card.inside} title="What Sift moves files into"
                        onChange={(inside) => onChange({...card, inside})}/>
                <span className="folder_tools">
                    <button className="panel_button" onClick={() => onMove(-1)} disabled={first}
                            aria-label={`Move ${card.ownName} up`} title="Move up">
                        <ChevronUp size={14} aria-hidden/>
                    </button>
                    <button className="panel_button" onClick={() => onMove(1)} disabled={last}
                            aria-label={`Move ${card.ownName} down`} title="Move down">
                        <ChevronDown size={14} aria-hidden/>
                    </button>
                    <button className="panel_button" onClick={onRemove}
                            aria-label={`Remove ${card.ownName} from the list`}
                            title="Remove from the list (the folder itself stays)">
                        <X size={14} aria-hidden/>
                    </button>
                </span>
            </div>
            {onGrab && (
                <span className="folder_grip" onPointerDown={onGrab} title="Drag to change the order">
                    <GripVertical size={14} aria-hidden/>
                </span>
            )}

            {gone ? (
                <div className="folder_body">
                    <span className="folder_label folder_label--warn">{card.problem}</span>
                </div>
            ) : !card.inside ? (
                <div className="folder_body" style={colour(place)}>
                    <Keywords label="Keywords" words={card.keywords}
                              onChange={(keywords) => onChange({...card, keywords})}/>
                </div>
            ) : card.found.length === 0 ? (
                <div className="folder_body">
                    <span className="folder_label">No folders in it yet.</span>
                </div>
            ) : (
                <div className="folder_body">
                    {card.found.map((found, index) => (
                        <FoundChip key={found.name} found={found} place={place + index} open={found === open}
                                   onClick={() => onOpen(found === open ? undefined : found.name)}/>
                    ))}
                </div>
            )}
            {open && !gone && (
                <div className="folder_body folder_body--sub">
                    {/* The key: a fresh field for each folder, so that a word half typed for one is not kept
                        for the next. */}
                    <Keywords key={open.name} label={`Keywords for ${open.label}`} words={open.keywords}
                              onChange={(keywords) => setFound(open.name, keywords)}/>
                </div>
            )}
        </li>
    );
}

type ChipProps = {
    found: FoundFolder;
    place: number;
    open: boolean;
    onClick(): void;
};

/** A folder found inside another, drawn as the button it is in the panel. The number is how many keywords it has. */
function FoundChip({found, place, open, onClick}: ChipProps) {
    return (
        <button className="folder_chip" style={colour(place)} aria-expanded={open} onClick={onClick}
                title={`Keywords for ${found.label}`}>
            <span className="sift_dot"/>
            {found.label}
            {found.keywords.length > 0 && <small>{found.keywords.length}</small>}
        </button>
    );
}

type NameProps = {
    name: string;
    /** The folder's own name: what the button says when no other is given. */
    ownName: string;
    onChange(name: string): void;
};

/** The name on a folder's button. It is kept when the field is left, or with Enter. Escape leaves it as it was. */
function NameField({name, ownName, onChange}: NameProps) {
    // What is being typed. `null` when the field shows the name as it is kept.
    const [draft, setDraft] = useState<string | null>(null);
    const dropped = useRef(false);

    const leave = () => {
        if (!dropped.current && draft !== null && draft.trim() !== name) onChange(draft.trim());
        dropped.current = false;
        setDraft(null);
    };

    return (
        <input className="folder_name" value={draft ?? name} placeholder={ownName} spellCheck={false}
               maxLength={40} aria-label={`The name on the button of ${ownName}`}
               title="The name on its button. Click to change it."
               onChange={(event) => setDraft(event.target.value)} onBlur={leave}
               onKeyDown={(event) => {
                   if (event.key !== "Enter" && event.key !== "Escape") return;
                   dropped.current = event.key === "Escape";
                   event.currentTarget.blur();
               }}/>
    );
}

type KeywordsProps = {
    label: string;
    words: string[];
    onChange(words: string[]): void;
};

/**
 * A folder's keywords, and the way to add one. Enter keeps the word and asks for the next. Escape and the X in the
 * field end without it. A click elsewhere keeps it and ends.
 */
function Keywords({label, words, onChange}: KeywordsProps) {
    const [typing, setTyping] = useState(false);
    const [draft, setDraft] = useState("");
    // Set when the field ends without its word: taking the field away can count as leaving it, which keeps the word.
    const dropped = useRef(false);

    /** Keeps what was typed, unless the folder has the word already. Says whether there was a word at all. */
    const keep = () => {
        const word = draft.trim();
        if (word && !words.some((other) => other.toLowerCase() === word.toLowerCase())) onChange([...words, word]);
        setDraft("");
        return word !== "";
    };
    const close = () => {
        setDraft("");
        setTyping(false);
    };
    /** Ends without the word. */
    const drop = () => {
        dropped.current = true;
        close();
    };

    return (
        <>
            <span className="folder_label">{label}</span>
            {words.map((word) => (
                <span key={word} className="folder_word">
                    {word}
                    <button onClick={() => onChange(words.filter((other) => other !== word))}
                            aria-label={`Remove the keyword ${word}`} title="Remove">
                        <X size={10} aria-hidden/>
                    </button>
                </span>
            ))}
            {typing ? (
                <span className="folder_word folder_word--new">
                    <input autoFocus value={draft} placeholder="a word" maxLength={24} spellCheck={false}
                           aria-label="A new keyword"
                           onChange={(event) => setDraft(event.target.value)}
                           onBlur={() => {
                               if (!dropped.current) keep();
                               close();
                           }}
                           onKeyDown={(event) => {
                               if (event.key === "Escape" || (event.key === "Enter" && !keep())) drop();
                           }}/>
                    {/* Pressing it does not take the keyboard from the field: leaving the field keeps the word. */}
                    <button onMouseDown={(event) => event.preventDefault()} onClick={drop}
                            aria-label="Cancel the new keyword" title="Cancel (Esc)">
                        <X size={10} aria-hidden/>
                    </button>
                </span>
            ) : (
                <button className="folder_add" title={ABOUT_KEYWORDS}
                        onClick={() => {
                            dropped.current = false;
                            setTyping(true);
                        }}>
                    + keyword
                </button>
            )}
        </>
    );
}
