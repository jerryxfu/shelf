import {Ellipsis, X} from "lucide-react";

import {previewOf, type ShelfItem} from "./api.ts";
import {useDragOut} from "./dragOut.ts";
import {formatSize, kindOf} from "../format.ts";
import Preview from "../panel/Preview.tsx";
import {Marked} from "../panel/Search.tsx";

type Props = {
    item: ShelfItem;
    /** The words of the search: the parts of the name that match them are marked. */
    words: readonly string[];
    /** Whether the row's menu is the one that shows. */
    menuOpen: boolean;
    /** The file may have left its place: the drag ended on something that took it. */
    onMoved(): void;
    /** The row was clicked. */
    onOpen(): void;
    /** The three dots were clicked: `button` is where the menu hangs from. */
    onMenu(button: HTMLElement): void;
    onRemove(): void;
};

/**
 * A file on the shelf, in a group or not, drawn as a file is in Sift: its picture, its name, and under it its kind
 * and size. A click opens it, and a drag takes a copy out. At its right end, a menu and the X that takes it off the
 * shelf. A row whose file is gone is dimmed, says so, and opens nothing.
 */
export default function Row({item, words, menuOpen, onMoved, onOpen, onMenu, onRemove}: Props) {
    const drag = useDragOut(item.path, onMoved, () => {
        if (!item.missing) onOpen();
    });
    const meta = item.isDir ? "Folder" : [kindOf(item.name), item.size === null ? "" : formatSize(item.size)]
        .filter(Boolean).join(" · ");

    return (
        <li className={item.missing ? "shelf_row shelf_row--missing" : "shelf_row"} {...drag}
            title={item.missing ? `Could not find ${item.path}` : `${item.path}\nClick to open. Drag to take a copy out.`}>
            {/* A file that came back is asked about again: its picture may be another one. */}
            <Preview id={`shelf/${item.missing ? "missing" : "there"}/${item.path}`} folder={item.isDir}
                     ask={(scale) => previewOf(item.id, scale)}/>
            <span className="shelf_text">
                <span className="shelf_name"><Marked name={item.name} words={words}/></span>
                {item.missing
                    ? <span className="shelf_meta shelf_meta--warn">Could not find</span>
                    : <span className="shelf_meta">{meta}</span>}
            </span>
            {/* Both always visible, not only on hover: a panel that is not the active window may get no hover. */}
            <button className="panel_button" onClick={(event) => onMenu(event.currentTarget)}
                    aria-haspopup="menu" aria-expanded={menuOpen} aria-label={`More for ${item.name}`} title="More">
                <Ellipsis size={13} aria-hidden/>
            </button>
            <button className="panel_button" onClick={onRemove}
                    aria-label={`Remove ${item.name} from the shelf`}
                    title="Remove from the shelf (the file stays where it is)">
                <X size={13} aria-hidden/>
            </button>
        </li>
    );
}
