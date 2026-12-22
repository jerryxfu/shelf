// What the AI page of the settings window asks the core: src-tauri/src/modules/ai/commands.rs. These work with the
// module off too. A command that changes something answers with the page as it is now, and rejects with one plain
// line when the change could not be made.

import {invoke} from "@tauri-apps/api/core";

import {inTurn} from "../settings/api.ts";

export type AiSetup = {
    /** Why the module's part of settings.json cannot be read, when it cannot. Nothing can be changed then. */
    problem: string | null;
    /** The model server's address, as "http://localhost:1234". */
    server: string;
    /** Whether that address is another computer: the text of files is then sent there. */
    elsewhere: boolean;
    /** The model to ask, by its name on the server. Empty: the one that is loaded, or else the first of `models`. */
    model: string;
    /** Whether Sift asks the model for a folder when a file's name gives none. */
    sift: boolean;
    /** The models the server offers. Empty when it does not answer. */
    models: string[];
    /** Why the server gave no list, in one line. `null` when it answers. */
    trouble: string | null;
};

/** The page, with what the server answers now. */
export const readAi = () => invoke<AiSetup>("ai_settings");

/** Sets the model server's address. An empty one is LM Studio's own again. */
export const setServer = (server: string) => inTurn(() => invoke<AiSetup>("ai_set_server", {server}));

/** Sets the model to ask. An empty name leaves the choice to the server. */
export const setModel = (model: string) => inTurn(() => invoke<AiSetup>("ai_set_model", {model}));

/** Sets whether Sift asks the model. */
export const setSift = (on: boolean) => inTurn(() => invoke<AiSetup>("ai_set_sift", {on}));
