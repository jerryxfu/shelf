/** Whether this is macOS. The other system Shelf runs on is Windows. */
export const isMac = navigator.userAgent.includes("Mac OS X");

/** The system's file manager, as its buttons name it. */
export const fileManager = isMac ? "Finder" : "Explorer";
