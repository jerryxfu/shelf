import {StrictMode} from "react";
import {createRoot} from "react-dom/client";
import {getCurrentWindow} from "@tauri-apps/api/window";

import "./index.scss";
import "./panel/themes.scss";
import Panel from "./panel/Panel.tsx";
import {startTheme} from "./panel/theme.ts";
import {isMac} from "./platform.ts";
import Settings from "./settings/Settings.tsx";

// macOS puts its own translucent material behind the page; elsewhere the page paints its background (index.scss).
// A theme paints over either one.
document.documentElement.dataset.platform = isMac ? "macos" : "other";
startTheme();

// One page for both of Shelf's windows. The core names the window it makes for the settings "settings"
// (src-tauri/src/settings_window.rs). The other one is the panel.
const inSettings = getCurrentWindow().label === "settings";

createRoot(document.getElementById("root")!).render(
    <StrictMode>
        {inSettings ? <Settings/> : <Panel/>}
    </StrictMode>,
);
