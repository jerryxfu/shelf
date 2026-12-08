// What the page asks the core itself: src-tauri/src/commands.rs. Each module's own commands are in its folder.

import {invoke} from "@tauri-apps/api/core";

import {on} from "../settings/api.ts";

export type RunningModule = {
    /** The module's id in the core, such as "shelf". */
    id: string;
    /** Its name for people. */
    name: string;
};

/** The modules that run and have a view in the panel, in the order to show them. */
export const runningModules = () => invoke<RunningModule[]>("modules_running");

export const hidePanel = () => invoke<void>("panel_hide");

/**
 * The tab the panel was asked to show, by its module's id, once. `null` most of the time: the panel then shows the
 * tab used last. Sift asks for its tab when one of its notifications is clicked.
 */
export const askedTab = () => invoke<string | null>("panel_asked_tab");

/** The theme for light mode and for dark mode, by name. "system" is the system's own look. */
export type Theme = {
    light: string;
    dark: string;
};

/** The theme settings.json names, read now. */
export const panelTheme = () => invoke<Theme>("panel_theme");

/**
 * The pointer came over the panel. The core says so on macOS, where the page itself only hears the pointer while
 * the panel has the keyboard, which it seldom has.
 */
export const onPointerCame = (heard: () => void) => on("panel-pointer", heard);
