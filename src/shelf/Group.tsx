import type {ReactNode} from "react";
import {ChevronDown, Ellipsis} from "lucide-react";

import type {ShelfGroup} from "./api.ts";
import NameField from "./NameField.tsx";

type Props = {
    group: ShelfGroup;
    /**
     * During a search: how many of its rows match. The card then says "1 of 3", is unfolded whatever its fold, and
     * has no "Open all": it would open rows that are out of sight.
     */
    found?: number;
    /**
     * Whether its name is being typed, and from what: "name" starts from the name it has, "new" from an empty
     * field, for a group that was just made of one row.
     */
    naming?: "name" | "new";
    /** Whether files from another app are held over the card: a drop puts them in this group. */
    receiving: boolean;
    /** Whether the group's menu is the one that shows. */
    menuOpen: boolean;
    /** Its rows, drawn by the view as the rows with no group are. */
    children: ReactNode;
    onFold(): void;
    onOpenAll(): void;
    /** The three dots were clicked: `button` is where the menu hangs from. */
    onMenu(button: HTMLElement): void;
    /** The name's field is done. With nothing typed, or without `name`, the group keeps the name it has. */
    onNamed(name?: string): void;
};

/**
 * A group: a card with a fold arrow, its name, how many rows it has, "Open all" and a menu. Under it, its rows. A
 * group with no row stays, and says so. Files dropped on the card go to the end of the group, folded or not.
 */
export default function Group({
    group, found, naming, receiving, menuOpen, children, onFold, onOpenAll, onMenu, onNamed,
}: Props) {
    const count = group.items.length;
    const searching = found !== undefined;
    const folded = group.folded && !searching;
    let className = "shelf_group";
    if (folded) className += " shelf_group--folded";
    if (receiving) className += " shelf_group--receiving";

    return (
        // `data-group` is how a place on the panel is matched to a card (dropTarget.ts).
        <li className={className} data-group={group.id}>
            <div className="shelf_group_head">
                {naming ? <>
                    <span className="shelf_arrow"><ChevronDown size={13} aria-hidden/></span>
                    <NameField name={naming === "new" ? "" : group.name} onKeep={onNamed} onDrop={onNamed}/>
                </> : <>
                    {/* During a search the arrow folds nothing: the fold it would change is not the one in sight. */}
                    <button className="shelf_fold" onClick={searching ? undefined : onFold} aria-expanded={!folded}
                            title={searching ? undefined : folded ? "Unfold" : "Fold"}>
                        <span className="shelf_arrow"><ChevronDown size={13} aria-hidden/></span>
                        <b>{group.name}</b>
                        <i>{searching ? `${found} of ${count}` : count}</i>
                    </button>
                    {count > 0 && !searching && (
                        <button className="shelf_word" onClick={onOpenAll}
                                title={count === 1 ? "Open its file" : `Open its ${count} files`}>
                            Open all
                        </button>
                    )}
                    <button className="panel_button" onClick={(event) => onMenu(event.currentTarget)}
                            aria-haspopup="menu" aria-expanded={menuOpen} aria-label={`More for ${group.name}`}
                            title="More">
                        <Ellipsis size={13} aria-hidden/>
                    </button>
                </>}
            </div>
            {!folded && (count > 0 ? <ul>{children}</ul> : <p className="shelf_none">No file yet.</p>)}
        </li>
    );
}
