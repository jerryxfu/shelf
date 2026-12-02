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
    /** What a model said, when it guessed this folder for the file. Such a folder is the first of the choices. */
    model?: {
        /** Whether it said that the clues plainly point to the folder. */
        sure: boolean;
        /** Why, in a few words. */
        reason: string;
    };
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
    /** Whether a model is being asked where the file goes, or the file waits for its turn. */
    asking: boolean;
    /** Whether the file is worth asking a model about. The page says so when its card comes into view. */
    ask: boolean;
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
 * Says which cards are in view, by the names of their files, in the order they show. The core asks a model about the
 * ones worth asking about, one at a time, and says "look again" at each answer. A file whose card left the view
 * before its turn is not asked about.
 */
export const seeFiles = (names: string[]) => invoke<void>("sift_in_view", {names});

/**
 * Something changed in the watched folder: a file arrived, left, or was renamed. The core watches it
 * (src-tauri/src/modules/sift/watch.rs) and says so once per burst of changes.
 */
export const onFolderChanged = (heard: () => void) => on("sift-changed", heard);

/** A file that was filed: what its filed line needs. */
export type FiledFile = {
    /** The id of the move in the log, for `undoFiling`. */
    action: number;
    name: string;
    /** The name it has in the folder, when a number was added to keep it next to a file of the same name. */
    renamed: string | null;
    /** The folder it went to. */
    folder: Choice;
    /** When it had arrived, in milliseconds since 1970. */
    arrived: number;
};

/** Why a file was not filed. `fileInto` rejects with it. */
export type Refused = {
    /** One plain line for the file's card. */
    message: string;
    /** Whether a file of the same name is in the way. The card then offers to keep both. */
    inTheWay: boolean;
};

/**
 * Moves a file into a folder: the `path` of one of its choices. With `keepBoth`, a file of the same name in the
 * folder is not in the way: this one gets a number in its name. Rejects with a `Refused`.
 */
export const fileInto = (name: string, folder: string, keepBoth = false) => (
    invoke<FiledFile>("sift_file", {name, folder, keepBoth})
);

/**
 * The files filed away from the panel since this was last asked, as from a notification. The core hands each over
 * once.
 */
export const takeFiled = () => invoke<FiledFile[]>("sift_filed_unseen");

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
    /** Whether a new file with a sure guess is moved without a click. It only counts with `notify`. */
    autoMove: boolean;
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

/** Sets whether Sift moves a new file by itself when its guess is sure. A notification says where it went. */
export const setAutoMove = (on: boolean) => inTurn(() => invoke<SiftSetup>("sift_set_auto_move", {on}));

/**
 * Asks the model the settings name where a made-up file goes, among made-up folders. Answers with one line: what the
 * model said, and how long it took. Rejects with one line when no answer came.
 */
export const tryModel = () => invoke<string>("sift_try_model");

/**
 * How often the model's guess was the folder a file went to, in one line, counted from the action log: "The model
 * was right 12 times out of 15."
 */
export const modelTally = () => invoke<string>("sift_model_tally");
