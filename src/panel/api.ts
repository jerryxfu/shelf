// What the page asks the core itself: src-tauri/src/commands.rs. Each module's own commands are in its folder.

import {invoke} from "@tauri-apps/api/core";

export type RunningModule = {
    /** The module's id in the core, such as "shelf". */
    id: string;
    /** Its name for people. */
    name: string;
};

/** The modules that run and have a view in the panel, in the order to show them. */
export const runningModules = () => invoke<RunningModule[]>("modules_running");

export const hidePanel = () => invoke<void>("panel_hide");

/** The panel's theme for light mode and for dark mode, by name. "system" is the system's own look. */
export type Theme = {
    light: string;
    dark: string;
};

/** The theme settings.json names, read now. */
export const panelTheme = () => invoke<Theme>("panel_theme");

/** Shows settings.json in Finder or Explorer, for the person to open and edit. */
export const showSettingsFile = () => invoke<void>("settings_show");
