// Sift's commands in the core: src-tauri/src/modules/sift/commands.rs. The page names a file by its name in the
// watched folder, never by a path, and a folder by the path the core gave for it. When something goes wrong they
// reject with one plain line, to show on the row.

import {invoke} from "@tauri-apps/api/core";

import {inTurn, on} from "../settings/api.ts";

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
        /** Whether the settings window is the place to fix it, or to read more about it. */
        inSettings: boolean;
    };

/** Looks at the folders now. */
export const listFiles = () => invoke<Listing>("sift_list");

/**
 * Something changed in the watched folder: a file arrived, left, or was renamed. The core watches it
 * (src-tauri/src/modules/sift/watch.rs) and says so once per burst of changes.
 */
export const onFolderChanged = (heard: () => void) => on("sift-changed", heard);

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

// Sift's page of the settings window: src-tauri/src/modules/sift/setup.rs. These work with the module off too.

/** A folder found inside another. */
export type FoundFolder = {
    /** Its own name, in the folder it is in. */
    name: string;
    keywords: string[];
    /** The name on its button. */
    label: string;
};

/** One card of the list of folders: a line of "folders" in settings.json. */
export type FolderCard = {
    /** The folder, as settings.json writes it. */
    path: string;
    /** True: the folders inside it are filed into. False: the folder itself is. */
    inside: boolean;
    /** The name on its button. Empty means the folder's own name. For a folder by itself. */
    name: string;
    /** For a folder by itself. */
    keywords: string[];
    /** The folders found inside it, each with its keywords. For a folder of folders. */
    found: FoundFolder[];
    /** The folder's own name: the end of its path. */
    ownName: string;
    /** Why Sift cannot use this line, in one sentence. `null` when it can. */
    problem: string | null;
};

export type SiftSetup = {
    /** Why Sift's part of settings.json cannot be read, when it cannot. Nothing can be changed then. */
    problem: string | null;
    cards: FolderCard[];
    /** The folder new files arrive in. */
    watched: {
        path: string;
        name: string;
        /** Whether the person chose it. False for the system's Downloads folder. */
        chosen: boolean;
        problem: string | null;
    };
    /** How many days a hidden file stays hidden. 0 means for good. */
    hideDays: number;
    /** Whether a notification says so when a new file has a guess. */
    notify: boolean;
    /** Whether Shelf may post notifications. "unavailable": this build cannot, or this system has none yet. */
    mayNotify: "allowed" | "notAsked" | "denied" | "unavailable" | null;
};

export const readSetup = () => invoke<SiftSetup>("sift_settings");

/** Saves the list as it is now: its order, what each card is, its name and its keywords. */
export const saveFolders = (cards: FolderCard[]) => inTurn(() => invoke<SiftSetup>("sift_set_folders", {cards}));

/** Adds folders at the end of the list, by their full paths. One that is there already is refused. */
export const addFolders = (folders: string[]) => inTurn(() => invoke<SiftSetup>("sift_add_folders", {folders}));

/** Sets the folder new files arrive in. `null` is the system's Downloads folder. */
export const setWatched = (folder: string | null) => inTurn(() => invoke<SiftSetup>("sift_set_watched", {folder}));

export const setHideDays = (days: number) => inTurn(() => invoke<SiftSetup>("sift_set_hide_days", {days}));

/** Sets whether a notification says so when a new file has a guess. Switched on, the system asks the person once. */
export const setNotify = (on: boolean) => inTurn(() => invoke<SiftSetup>("sift_set_notify", {on}));
