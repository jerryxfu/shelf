// The shelf's commands in the core: src-tauri/src/modules/shelf/commands.rs. Each one that changes the shelf answers
// with the shelf as it is now. When the Shelf module is off they reject with a message.

import {invoke} from "@tauri-apps/api/core";

import {on} from "../settings/api.ts";

export type ShelfItem = {
    id: number;
    path: string;
    name: string;
    /** In bytes. `null` for a folder. */
    size: number | null;
    isDir: boolean;
    /** Whether the file was not there at the last look. The row stays: the file may come back. */
    missing: boolean;
};

/** Rows under a name. */
export type ShelfGroup = {
    id: number;
    name: string;
    /** Whether its rows are folded away. The core keeps it: the page goes each time the panel is hidden. */
    folded: boolean;
    items: ShelfItem[];
};

/** The whole shelf: the rows with no group, then the groups. */
export type Shelf = {
    items: ShelfItem[];
    groups: ShelfGroup[];
};

export const listShelf = () => invoke<Shelf>("shelf_items");

/**
 * Puts dropped files on the shelf. With a group's id they go to the end of that group, and one that is on the shelf
 * already moves there. With `null` they get no group, and one that is on the shelf already stays where it is.
 */
export const addPaths = (paths: string[], group: number | null) => invoke<Shelf>("shelf_add", {paths, group});

/** Takes a row off the shelf. The file stays where it is. */
export const removeItem = (id: number) => invoke<Shelf>("shelf_remove", {id});

/** Opens a row's file in its default app, as a double click in Finder does. Rejects with a line to show. */
export const openItem = (id: number) => invoke<void>("shelf_open", {id});

/** Shows a row's file in Finder, or in Explorer. Rejects with a line to show. */
export const showItem = (id: number) => invoke<void>("shelf_show", {id});

/**
 * A row's picture as Finder shows it, as the bytes of a PNG. Rejects when there is none, as on Windows for now.
 * `scale` is the screen's pixels per point.
 */
export const previewOf = (id: number, scale: number) => invoke<ArrayBuffer>("shelf_preview", {id, scale});

/** Makes a group, under this name, of the rows with no group. It goes first among the groups. */
export const keepAsGroup = (name: string) => invoke<Shelf>("shelf_keep_as_group", {name});

/** Moves a row to the end of a group, or with `null` to the end of the rows with no group. */
export const moveItem = (id: number, group: number | null) => invoke<Shelf>("shelf_move", {id, group});

/** Makes a group of one row, named "New group" for now. Answers with the shelf and the new group's id. */
export const moveToNewGroup = (id: number) => invoke<{shelf: Shelf; group: number}>("shelf_move_to_new_group", {id});

export const renameGroup = (id: number, name: string) => invoke<Shelf>("shelf_rename_group", {id, name});

export const foldGroup = (id: number, folded: boolean) => invoke<Shelf>("shelf_fold_group", {id, folded});

/** Takes a group and its rows off the shelf. The files stay where they are. */
export const removeGroup = (id: number) => invoke<Shelf>("shelf_remove_group", {id});

/** Undo of `removeGroup`, for the group removed last: it goes back to its place. */
export const restoreGroup = (id: number) => invoke<Shelf>("shelf_restore_group", {id});

/** Opens every file of a group. Rejects with a line to show when some did not open. */
export const openGroup = (id: number) => invoke<void>("shelf_open_group", {id});

/** The Office app in front, by its name: "PowerPoint", "Word" or "Excel". `null` for any other app, and on Windows. */
export const frontApp = () => invoke<string | null>("shelf_front_app");

/** Another app came to the front. `frontApp` says whether it is one the shelf can ask. */
export const onFrontChanged = (heard: () => void) => on("shelf-front", heard);

/** What `addOpen` answers: the shelf as it is now, and at most one line to show. `trouble` is the orange one. */
export type AddedOpen = {
    shelf: Shelf;
    note: string | null;
    trouble: string | null;
};

/**
 * Asks an Office app, by its name, which files are open, and puts them on the shelf with no group. The first
 * time, macOS asks the person whether Shelf may. Rejects with a line to show when the app gave no answer.
 */
export const addOpen = (from: string) => invoke<AddedOpen>("shelf_add_open", {from});
