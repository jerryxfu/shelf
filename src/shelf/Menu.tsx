import {type ReactNode, useEffect, useLayoutEffect, useRef, useState} from "react";

/** One line of a menu: something to pick, a small heading, or a divider. */
export type Entry =
    | {
        label: string;
        icon: ReactNode;
        /** A tooltip, for what the label leaves unsaid. */
        title?: string;
        /** Greyed, and picks nothing. */
        disabled?: boolean;
        onPick(): void;
    }
    | {heading: string}
    | "divider";

type Props = {
    /** The button the menu hangs from. */
    anchor: HTMLElement;
    entries: Entry[];
    onClose(): void;
};

/** The room between the menu and its button, and between the menu and the view's edges, in pixels. */
const GAP = 2;
const EDGE = 4;

/**
 * A small menu inside the panel. It goes under its button, or over it when there is no room under. A click
 * elsewhere and Escape close it. The caller draws one at a time.
 *
 * It is placed against the element it is drawn in, which must be positioned (`position: relative`): the shelf's view.
 */
export default function Menu({anchor, entries, onClose}: Props) {
    const box = useRef<HTMLDivElement>(null);
    // Where it goes, once it has been measured. Until then it is drawn unseen.
    const [place, setPlace] = useState<{top: number; right: number}>();

    useLayoutEffect(() => {
        const menu = box.current;
        const within = menu?.offsetParent;
        if (!menu || !within) return;
        const frame = within.getBoundingClientRect();
        const button = anchor.getBoundingClientRect();
        let top = button.bottom - frame.top + GAP;
        if (top + menu.offsetHeight > frame.height - EDGE) {
            top = Math.max(EDGE, button.top - frame.top - menu.offsetHeight - GAP);
        }
        setPlace({top, right: frame.right - button.right});
    }, [anchor, entries.length]);

    useEffect(() => {
        // A press anywhere but in the menu closes it. In the shelf's view the press lands on the veil drawn under
        // the menu, and does nothing else: it would otherwise open the row under it.
        const onPress = (event: PointerEvent) => {
            if (!box.current?.contains(event.target as Node)) onClose();
        };
        const onKey = (event: KeyboardEvent) => {
            if (event.key !== "Escape") return;
            // Said so that this Escape closes the menu and nothing more: it would otherwise empty the search too.
            event.preventDefault();
            onClose();
        };
        document.addEventListener("pointerdown", onPress, true);
        document.addEventListener("keydown", onKey);
        // Another app was clicked.
        window.addEventListener("blur", onClose);
        return () => {
            document.removeEventListener("pointerdown", onPress, true);
            document.removeEventListener("keydown", onKey);
            window.removeEventListener("blur", onClose);
        };
    }, [onClose]);

    return (
        <>
            <div className="shelf_veil"/>
            <div className="shelf_menu" role="menu" ref={box}
                 style={place ? {top: place.top, right: place.right} : {visibility: "hidden"}}>
                {entries.map((entry, index) => {
                    if (entry === "divider") return <hr key={index}/>;
                    if ("heading" in entry) return <small key={index}>{entry.heading}</small>;
                    return (
                        <button key={index} role="menuitem" disabled={entry.disabled} title={entry.title}
                                onClick={() => {
                                    onClose();
                                    entry.onPick();
                                }}>
                            {entry.icon}
                            <span>{entry.label}</span>
                        </button>
                    );
                })}
            </div>
        </>
    );
}
