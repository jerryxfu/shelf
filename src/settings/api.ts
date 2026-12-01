// What the page asks the core about the settings and their window: src-tauri/src/settings_window.rs. Sift's own
// settings are in src/sift/api.ts. A command that changes something answers with its page as it is now, and rejects
// with one plain line when the change could not be made.

import {invoke} from "@tauri-apps/api/core";
import {listen} from "@tauri-apps/api/event";

import type {Theme} from "../panel/api.ts";

/** The pages of the settings window, by id. A module's page has the module's id. */
export type PageId = "general" | "sift" | "ai" | "storage";

/** Opens the settings window, or brings it to the front. Without a page, it shows the one that showed last. */
export const openSettings = (page?: PageId) => invoke<void>("settings_open", {page});

/**
 * The pages that have something for the person to look at, by id: "sift" when a folder on its list is not there,
 * "storage" when one of Shelf's own files has grown large. The gear in the panel and the page's name in the sidebar
 * get an orange dot.
 */
export const pagesToLookAt = () => invoke<PageId[]>("settings_need_a_look");

/** A module and its switch. */
export type ModuleSwitch = {
    id: string;
    name: string;
    /** What it does, in a few words. */
    about: string;
    /** What settings.json says. It counts from the next start. */
    on: boolean;
    /** Whether the module runs now. */
    running: boolean;
};

export type General = {
    /** The modules this system supports, in the order to show them. */
    modules: ModuleSwitch[];
    theme: Theme;
    /** Why settings.json cannot be read, when it cannot. Nothing can be changed until it is fixed by hand. */
    problem: string | null;
};

export const readGeneral = () => invoke<General>("settings_general");

/** Switches a module on or off. It starts or stops at the next start of Shelf. */
export const setModule = (id: string, on: boolean) => inTurn(() => invoke<General>("settings_set_module", {id, on}));

export const saveTheme = (theme: Theme) => inTurn(() => invoke<General>("settings_set_theme", {theme}));

/** Quits Shelf and starts it again. */
export const restartShelf = () => invoke<void>("app_restart");

/** Asks for a folder with the system's own picker. `null` when the person cancels. */
export const pickFolder = () => invoke<string | null>("settings_pick_folder");

/** One of Shelf's own files. */
export type StoredFile = {
    /** Its name in the folder, such as "actions.jsonl". */
    file: string;
    title: string;
    /** What it is for, in one line. */
    about: string;
    /** In bytes. 0 when the file is not there. */
    size: number;
    /** What is in it, in a few words. May be empty. */
    detail: string;
    /** What its button does. `null` for a file with no button. */
    warning: string | null;
    /** The word on its button: "Clear", or "Reset" for the settings. */
    verb: string;
    /** Whether it has grown large enough to say so, in orange. */
    large: boolean;
};

export type Storage = {
    /** The folder the files are in. */
    folder: string;
    files: StoredFile[];
};

export const readStorage = () => invoke<Storage>("storage_files");

/** The settings file's name among Shelf's own files. Clearing it resets the settings. */
export const SETTINGS_FILE = "settings.json";

/**
 * Clears one of Shelf's own files. For the settings file it resets the settings, and the file is kept under another
 * name.
 */
export const clearStored = (file: string) => inTurn(() => invoke<Storage>("storage_clear", {file}));

/** Shows Shelf's own files in Finder or Explorer, with settings.json selected. */
export const showStorage = () => invoke<void>("storage_show");

let last: Promise<unknown> = Promise.resolve();

/**
 * Runs the changes to the settings one after the other, in the order they were asked for. Each one reads the file
 * and writes it back: two at once could each write over what the other did.
 */
export function inTurn<T>(change: () => Promise<T>): Promise<T> {
    const mine = last.then(change, change);
    last = mine.catch(() => undefined);
    return mine;
}

/** Hears an event from the core. Gives back the way to stop listening, as an effect wants it. */
export function on<T>(event: string, heard: (payload: T) => void): () => void {
    const listening = listen<T>(event, ({payload}) => heard(payload));
    return () => void listening.then((stop) => stop());
}

/** A setting was changed, in the settings window. */
export const onSettingsChanged = (heard: () => void) => on("settings-changed", heard);

/** The action log was cleared: the moves it listed can no longer be undone. */
export const onLogCleared = (heard: () => void) => on("log-cleared", heard);

/** The panel is open, and was asked to show a tab: `askedTab` says which. */
export const onTabAsked = (heard: () => void) => on("panel-tab", heard);

/** The settings window is open, and was asked for again with a page to show. */
export const onPageAsked = (heard: (page: string) => void) => on("settings-page", heard);
