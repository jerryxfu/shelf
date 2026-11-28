import {StrictMode} from "react";
import {createRoot} from "react-dom/client";

import "./index.scss";
import "./panel/themes.scss";
import Panel from "./panel/Panel.tsx";
import {startTheme} from "./panel/theme.ts";
import {isMac} from "./platform.ts";

// macOS puts its own translucent material behind the page; elsewhere the page paints its background (index.scss).
// A theme paints over either one.
document.documentElement.dataset.platform = isMac ? "macos" : "other";
startTheme();

createRoot(document.getElementById("root")!).render(
    <StrictMode>
        <Panel/>
    </StrictMode>,
);
