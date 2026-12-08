// Which group's card files from another app are held over, or dropped on.

import {isMac} from "../platform.ts";

/**
 * The id of the group whose card is at this place, or `null` when no card is there: the rows with no group, the
 * header, a gap, the other view. `position` is what Tauri's drag and drop event gives.
 *
 * Tauri calls that place "physical" on both systems. On Windows it is: the window's own pixels. On macOS it is in
 * points all the same, which are the page's pixels (read in wry 0.57, `wkwebview/drag_drop.rs`).
 */
export function groupAt(position: {x: number; y: number}): number | null {
    const scale = isMac ? 1 : window.devicePixelRatio;
    const under = document.elementFromPoint(position.x / scale, position.y / scale);
    const card = under?.closest<HTMLElement>("[data-group]");
    return card ? Number(card.dataset.group) : null;
}
