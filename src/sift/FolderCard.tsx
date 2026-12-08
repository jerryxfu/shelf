import {type CSSProperties, type PointerEvent, type ReactNode, useRef, useState} from "react";
import {ChevronDown, ChevronUp, Folder, Folders, GripVertical, TriangleAlert, X} from "lucide-react";

import type {FolderCard as Card, FoundFolder} from "./api.ts";
import {Marked} from "../panel/Search.tsx";
import {matches} from "../panel/search.ts";
import {Choice, useLine} from "../settings/controls.tsx";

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
 *
 * The search finds a card by its name, by the names of the folders found inside it, and by the keywords. What
 * matched is marked where it shows. Keywords that are not in sight, those of a folder inside whose button is not
 * open, are said in a line at the bottom of the card.
 */
export default function FolderCard({card, place, first, last, held, opened, onChange, onMove, onRemove, onOpen, onGrab}: Props) {
    const gone = card.problem !== null;
    const open = card.inside ? card.found.find((found) => found.name === opened) : undefined;
    const Icon = gone ? TriangleAlert : card.inside ? Folders : Folder;

    const setFound = (name: string, keywords: string[]) => onChange({
        ...card,
        found: card.found.map((found) => (found.name === name ? {...found, keywords} : found)),
    });

    // A card that cannot be used shows no button and no keyword.
    const {hit, out, mark, words} = useLine(gone ? [card.ownName] : card.inside
        ? [card.ownName, ...card.found.flatMap((found) => [found.label, ...found.keywords])]
        : [card.name || card.ownName, ...card.keywords]);
    // The keywords that matched and are out of sight, each after the folder it is for.
    const unseen = card.inside && !gone ? card.found.filter((found) => found !== open).flatMap((found) => {
        const keywords = found.keywords.filter((keyword) => words.some((word) => matches(keyword, [word])));
        return keywords.length > 0 ? [{label: found.label, keywords}] : [];
    }) : [];

    let className = "folder_card set_card";
    if (gone) className += " folder_card--gone";
    if (held) className += " folder_card--held";
    if (out) className += " folder_card--out";

    return (
        <li className={className} data-card data-hit={hit || undefined}>
            <div className="folder_head">
                <span className="folder_icon" style={gone || card.inside ? undefined : colour(place)}>
                    <Icon size={17} aria-hidden/>
                </span>
                <span className="folder_text">
                    {card.inside
                        ? <span className="folder_name">{mark(card.ownName)}</span>
                        : <NameField name={card.name} ownName={card.ownName} words={words}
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
                    <Keywords label="Keywords" words={card.keywords} mark={mark}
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
                                   mark={mark}
                                   onClick={() => onOpen(found === open ? undefined : found.name)}/>
                    ))}
                </div>
            )}
            {open && !gone && (
                <div className="folder_body folder_body--sub">
                    {/* The key: a fresh field for each folder, so that a word half typed for one is not kept
                        for the next. */}
                    <Keywords key={open.name} label={`Keywords for ${open.label}`} words={open.keywords} mark={mark}
                              onChange={(keywords) => setFound(open.name, keywords)}/>
                </div>
            )}
            {unseen.length > 0 && (
                <div className="folder_body folder_unseen">
                    {unseen.map(({label, keywords}) => (
                        <span key={label} className="folder_label">
                            {label}:{" "}
                            {keywords.map((keyword, index) => <span key={keyword}>{index > 0 && ", "}{mark(keyword)}</span>)}
                        </span>
                    ))}
                </div>
            )}
        </li>
    );
}

type ChipProps = {
    found: FoundFolder;
    place: number;
    open: boolean;
    /** Marks what the search found in a text. */
    mark(text: string): ReactNode;
    onClick(): void;
};

/** A folder found inside another, drawn as the button it is in the panel. The number is how many keywords it has. */
function FoundChip({found, place, open, mark, onClick}: ChipProps) {
    return (
        <button className="folder_chip" style={colour(place)} aria-expanded={open} onClick={onClick}
                title={`Keywords for ${found.label}`}>
            <span className="sift_dot"/>
            <span>{mark(found.label)}</span>
            {found.keywords.length > 0 && <small>{found.keywords.length}</small>}
        </button>
    );
}

type NameProps = {
    name: string;
    /** The folder's own name: what the button says when no other is given. */
    ownName: string;
    /** The words of the search, when the card matches. */
    words: readonly string[];
    onChange(name: string): void;
};

/**
 * The name on a folder's button. It is kept when the field is left, or with Enter. Escape leaves it as it was.
 *
 * A field cannot show marks. So while the search has found something in the name, the name is drawn as words, with
 * its marks, and turns into the field when it is clicked or takes the keyboard.
 */
function NameField({name, ownName, words, onChange}: NameProps) {
    // What is being typed. `null` when the field shows the name as it is kept.
    const [draft, setDraft] = useState<string | null>(null);
    // Whether the marked name was clicked: the field is back, with the caret in it.
    const [asked, setAsked] = useState(false);
    const dropped = useRef(false);

    const leave = () => {
        if (!dropped.current && draft !== null && draft.trim() !== name) onChange(draft.trim());
        dropped.current = false;
        setDraft(null);
        setAsked(false);
    };

    const title = "The name on its button. Click to change it.";
    if (!asked && words.some((word) => matches(name || ownName, [word]))) {
        return (
            <span className="folder_name folder_name--marked" tabIndex={0} title={title}
                  onFocus={() => setAsked(true)}>
                <Marked name={name || ownName} words={words} some/>
            </span>
        );
    }

    return (
        <input className="folder_name" value={draft ?? name} placeholder={ownName} spellCheck={false}
               maxLength={40} aria-label={`The name on the button of ${ownName}`} title={title} autoFocus={asked}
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
    /** Marks what the search found in a text. */
    mark(text: string): ReactNode;
    onChange(words: string[]): void;
};

/**
 * A folder's keywords, and the way to add one. Enter keeps the word and asks for the next. Escape and the X in the
 * field end without it. A click elsewhere keeps it and ends.
 */
function Keywords({label, words, mark, onChange}: KeywordsProps) {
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
                    <span>{mark(word)}</span>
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
