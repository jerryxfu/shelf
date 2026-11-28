import {useCallback, useEffect, useState} from "react";
import {getCurrentWebview} from "@tauri-apps/api/webview";
import {File, Folder, Inbox, X} from "lucide-react";

import "./ShelfView.scss";
import {addPaths, listItems, removeItem, type ShelfItem} from "./api.ts";
import {isDraggingOut, useDragOut} from "./dragOut.ts";
import {formatSize} from "../format.ts";

type Props = {
    /** Whether the shelf is the view that shows. It takes dropped files either way. */
    active: boolean;
    /** How many files are on the shelf. */
    onCount(count: number): void;
    /** Files from another app are held over the panel, or no longer. */
    onReceiving(receiving: boolean): void;
    /** Files were dropped on the panel and put on the shelf. */
    onDropped(): void;
};

export default function ShelfView({active, onCount, onReceiving, onDropped}: Props) {
    const [items, setItems] = useState<ShelfItem[]>([]);

    const refresh = useCallback(() => {
        listItems().then(setItems, console.error);
    }, []);

    useEffect(() => {
        refresh();

        // Files dragged from Finder or another app. Tauri gives their paths, which a page's own drop event does not.
        const listening = getCurrentWebview().onDragDropEvent(({payload}) => {
            if (isDraggingOut()) return;

            if (payload.type === "enter" || payload.type === "over") {
                onReceiving(true);
            } else {
                onReceiving(false);
                if (payload.type === "drop") {
                    addPaths(payload.paths).then((items) => {
                        setItems(items);
                        onDropped();
                    }, console.error);
                }
            }
        });
        return () => {
            listening.then((stop) => stop());
        };
    }, [refresh, onReceiving, onDropped]);

    useEffect(() => onCount(items.length), [items.length, onCount]);

    return (
        <section className="shelf" hidden={!active} aria-label="Shelf">
            {items.length === 0 ? (
                <div className="shelf_empty">
                    <Inbox size={28} strokeWidth={1.5} aria-hidden/>
                    <p>Drop files here</p>
                </div>
            ) : (
                <ul className="shelf_list">
                    {items.map((item) => (
                        <Row key={item.id} item={item} onMoved={refresh}
                             onRemove={() => removeItem(item.id).then(setItems, console.error)}/>
                    ))}
                </ul>
            )}
        </section>
    );
}

type RowProps = {
    item: ShelfItem;
    /** The file may have left its place: the drag ended on something that took it. */
    onMoved(): void;
    onRemove(): void;
};

function Row({item, onMoved, onRemove}: RowProps) {
    const drag = useDragOut(item.path, onMoved);
    const Icon = item.isDir ? Folder : File;

    return (
        <li className="shelf_row" title={item.path} {...drag}>
            <Icon className="shelf_icon" size={18} strokeWidth={1.5} aria-hidden/>
            <span className="shelf_name">{item.name}</span>
            <span className="shelf_size">{item.size === null ? "Folder" : formatSize(item.size)}</span>
            {/* Always visible, not only on hover: a panel that is not the active window may get no hover. */}
            <button className="panel_button" onClick={onRemove}
                    aria-label={`Remove ${item.name} from the shelf`}
                    title="Remove from the shelf (the file stays where it is)">
                <X size={13} aria-hidden/>
            </button>
        </li>
    );
}
