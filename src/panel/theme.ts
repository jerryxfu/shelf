// The panel's theme: one for light mode and one for dark mode, from settings.json (src-tauri/src/theme.rs). The
// colours themselves are in themes.scss.

import {panelTheme, type Theme} from "./api.ts";

/** The themes the page has, and whether each is dark. "system" is the system's own look, in either mode. */
const DARK: Record<string, boolean> = {
    dawn: false,
    blush: false,
    glacier: false,
    latte: false,
    dusk: true,
    burgundy: true,
};

/** Where the theme read last is kept, so that the panel opens in it at once the next time. */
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

/**
 * Puts the theme on the page, and keeps it in step with the system's mode. Called once, before anything is drawn.
 *
 * The root gets `data-theme`, the theme's name, and `data-scheme`, "light" or "dark": the theme's own, or the system's
 * mode for "system". The styles go by those two.
 */
export function startTheme() {
    const systemDark = matchMedia("(prefers-color-scheme: dark)");
    let theme = kept();

    const apply = () => {
        const chosen = systemDark.matches ? theme.dark : theme.light;
        // A name this page does not have counts as "system".
        const name = chosen in DARK ? chosen : "system";
        const root = document.documentElement;
        root.dataset.theme = name;
        root.dataset.scheme = (name === "system" ? systemDark.matches : DARK[name]) ? "dark" : "light";
    };

    apply();
    systemDark.addEventListener("change", apply);
    // The settings file may have changed since the last time.
    panelTheme().then((read) => {
        theme = read;
        localStorage.setItem(KEPT, JSON.stringify(read));
        apply();
    }, console.error);
}
