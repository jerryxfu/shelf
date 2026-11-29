// The theme: one for light mode and one for dark mode, from settings.json (src-tauri/src/theme.rs). The panel and
// the settings window both wear it. The colours themselves are in themes.scss.

import {useSyncExternalStore} from "react";

import {panelTheme, type Theme} from "./api.ts";
import {onSettingsChanged} from "../settings/api.ts";

/** The themes the page has, and whether each is dark. "system" is the system's own look, in either mode. */
const DARK: Record<string, boolean> = {
    dawn: false,
    blush: false,
    glacier: false,
    latte: false,
    dusk: true,
    burgundy: true,
};

const names = (dark: boolean) => ["system", ...Object.keys(DARK).filter((name) => DARK[name] === dark)];

/** The themes to choose from for each of the system's modes, in the order to show them. */
export const THEMES = {light: names(false), dark: names(true)};

/** Where the theme read last is kept, so that a window opens in it at once the next time. */
const KEPT = "shelf.theme";

const SYSTEM: Theme = {light: "system", dark: "system"};

function kept(): Theme {
    try {
        const theme: unknown = JSON.parse(localStorage.getItem(KEPT) ?? "null");
        if (theme && typeof theme === "object" && "light" in theme && "dark" in theme) {
            return {light: String(theme.light), dark: String(theme.dark)};
        }
    } catch {
        // Not JSON: as if nothing was kept.
    }
    return SYSTEM;
}

const systemDark = matchMedia("(prefers-color-scheme: dark)");
let theme = kept();

/**
 * Puts the theme on the page. The root gets `data-theme`, the theme's name, and `data-scheme`, "light" or "dark":
 * the theme's own, or the system's mode for "system". The styles go by those two.
 */
function apply() {
    const chosen = systemDark.matches ? theme.dark : theme.light;
    // A name this page does not have counts as "system".
    const name = chosen in DARK ? chosen : "system";
    const root = document.documentElement;
    root.dataset.theme = name;
    root.dataset.scheme = (name === "system" ? systemDark.matches : DARK[name]) ? "dark" : "light";
}

/** Wears a theme from now on, and keeps it for the next time a window opens. */
export function wearTheme(next: Theme) {
    theme = next;
    localStorage.setItem(KEPT, JSON.stringify(next));
    apply();
}

/**
 * Puts the theme on the page, and keeps it in step with the system's mode and with the settings. Called once,
 * before anything is drawn.
 */
export function startTheme() {
    const read = () => panelTheme().then(wearTheme, console.error);

    apply();
    systemDark.addEventListener("change", apply);
    // The settings file may have changed since the last time, and may change while this window is open.
    void read();
    onSettingsChanged(() => void read());
}

const watchSystem = (changed: () => void) => {
    systemDark.addEventListener("change", changed);
    return () => systemDark.removeEventListener("change", changed);
};

/** Whether the system is in dark mode, kept up to date. */
export const useSystemDark = () => useSyncExternalStore(watchSystem, () => systemDark.matches);
