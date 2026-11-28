// Sift's commands in the core: src-tauri/src/modules/sift/commands.rs. The page names a file by its name in the
// watched folder, never by a path, and a folder by the path the core gave for it. When something goes wrong they
// reject with one plain line, to show on the row.

import {invoke} from "@tauri-apps/api/core";

/** A folder offered for a file. */
export type Choice = {
    /** The name on its button. */
    name: string;
    /** The folder itself. It is given back to the core to say which one was clicked. */
    path: string;
    /** Its place in the list of all the folders, from 0. Its colour goes by it. */
    place: number;
    /** Whether the file's name names the folder: by its name, or by one of its keywords. */
    named: boolean;
};

/** A file that waits to be filed. */
export type SiftFile = {
    path: string;
    name: string;
    /** In bytes. */
    size: number;
    /** When it arrived, in milliseconds since 1970. */
    arrived: number;
    /** Every folder to file into, the ones named in the file's name first. */
    choices: Choice[];
};

/** A hidden file: one line, with no folders to offer. */
export type HiddenFile = {
    name: string;
    /** When it arrived, in milliseconds since 1970. */
    arrived: number;
};

export type Listing =
    | {
        state: "ready";
        /** The files that arrived since Sift was switched on, newest first. */
        fresh: SiftFile[];
        /** The files that were there before, and the skipped ones, newest first. */
        older: SiftFile[];
        /** The hidden files, newest first. */
        hidden: HiddenFile[];
    }
    | {
        /** Nothing can be listed. */
        state: "stuck";
        /** What is wrong, in one line. */
        message: string;
        /** What to do about it. May be empty. */
        hint: string;
        /** Whether settings.json is the place to fix it. */
        inSettings: boolean;
    };

/** Looks at the folders now. */
export const listFiles = () => invoke<Listing>("sift_list");

/**
 * Moves a file into a folder: the `path` of one of its choices. Answers with the id of the action in the log, for
 * `undoFiling`.
 */
export const fileInto = (name: string, folder: string) => invoke<number>("sift_file", {name, folder});

export const undoFiling = (action: number) => invoke<void>("sift_undo", {action});

/** Skips a new file: "later". It stays where it is, and joins the older downloads. */
export const skipFile = (name: string) => invoke<void>("sift_skip", {name});

/** Takes a skip back: the file is new again. */
export const unskipFile = (name: string) => invoke<void>("sift_unskip", {name});

/** Hides a file: "not for a while". It stays where it is, and is listed apart until its time runs out. */
export const hideFile = (name: string) => invoke<void>("sift_hide", {name});

/** Hides every older download at once. Answers with the names of the files it hid, for `unhideFiles` to undo it. */
export const hideOlder = () => invoke<string[]>("sift_hide_older");

/** Shows hidden files again. They come back among the older downloads. */
export const unhideFiles = (names: string[]) => invoke<void>("sift_unhide", {names});

/** Shows a file in Finder or Explorer. */
export const showFile = (name: string) => invoke<void>("sift_show", {name});

/** Shows a filed file where it is now, in the folder it went to. `action` is what `fileInto` answered. */
export const showFiled = (action: number) => invoke<void>("sift_show_filed", {action});

/**
 * A file's picture as Finder shows it, as the bytes of a PNG. Rejects when there is none, as on Windows for now.
 * `scale` is the screen's pixels per point.
 */
export const previewOf = (name: string, scale: number) => invoke<ArrayBuffer>("sift_preview", {name, scale});
