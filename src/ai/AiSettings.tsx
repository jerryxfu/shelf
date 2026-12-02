import {useCallback, useEffect, useState} from "react";

import {type AiSetup, readAi, setModel, setServer, setSift} from "./api.ts";
import {isMac} from "../platform.ts";
import {Problem, Section, Switch, Title} from "../settings/controls.tsx";
import {modelTally, tryModel} from "../sift/api.ts";

type Props = {
    /** Changes each time the window comes to the front: the settings and the server are read again. */
    looks: number;
};

/**
 * The AI page of the settings window: where the model server is, which model to ask, who may ask, and a button to
 * try it. With no server the page says so in orange, and nothing else in Shelf does: the other modules work without
 * a model.
 */
export default function AiSettings({looks}: Props) {
    // `null` until the core has answered once.
    const [setup, setSetup] = useState<AiSetup | null>(null);
    // One plain line when a change could not be kept.
    const [note, setNote] = useState<string>();
    // The address as it is being typed. It is kept when the field is left, or with Enter.
    const [typed, setTyped] = useState<string>();
    // What the Try button gave: the model's answer, or why none came.
    const [tried, setTried] = useState<{line: string; good: boolean} | "asking">();

    // How often the model was right so far, in one line.
    const [tally, setTally] = useState<string>();

    const read = useCallback(() => {
        readAi().then(setSetup, (error: unknown) => setNote(String(error)));
        modelTally().then(setTally, () => setTally(undefined));
    }, []);
    useEffect(read, [read, looks]);

    /** After a change: shows the page as the core has it now, or says what went wrong and reads it again. */
    const settle = (change: Promise<AiSetup>) => {
        change.then((next) => {
            setNote(undefined);
            setSetup(next);
        }, (error: unknown) => {
            setNote(String(error));
            read();
        });
    };

    if (!setup) {
        return (
            <>
                <Title>AI</Title>
                {note && <p className="set_note">{note}</p>}
            </>
        );
    }
    if (setup.problem !== null) {
        return (
            <>
                <Title>AI</Title>
                <Problem text={setup.problem} onReset={read}/>
            </>
        );
    }

    const keepServer = () => {
        if (typed === undefined) return;
        setTyped(undefined);
        setTried(undefined);
        if (typed.trim() !== setup.server) settle(setServer(typed));
    };
    const tryIt = () => {
        setTried("asking");
        tryModel().then((line) => setTried({line, good: true}), (error: unknown) => setTried({line: String(error), good: false}));
    };
    // A model the settings name that the server does not list still shows, so that the list says what is set.
    const models = setup.model && !setup.models.includes(setup.model) ? [setup.model, ...setup.models] : setup.models;
    const count = setup.models.length;

    return (
        <>
            <Title>AI</Title>
            <p className="set_hint">
                A model that runs on this {isMac ? "Mac" : "computer"}, in an app such as LM Studio. Nothing leaves it.
            </p>
            {note && <p className="set_note">{note}</p>}

            <Section title="Model"/>
            <div className="set_card">
                <div className="set_line">
                    <span className="set_text">
                        <span>Server</span>
                        {setup.trouble === null
                            ? <small className="set_good">Answers. {count} model{count === 1 ? "" : "s"}.</small>
                            : <small className="set_warn">{setup.trouble}</small>}
                    </span>
                    <input className="set_field" aria-label="Server" spellCheck={false} autoCapitalize="off"
                           autoCorrect="off" value={typed ?? setup.server}
                           onChange={(event) => setTyped(event.target.value)} onBlur={keepServer}
                           onKeyDown={(event) => {
                               if (event.key === "Enter") event.currentTarget.blur();
                               if (event.key === "Escape") setTyped(undefined);
                           }}/>
                </div>
                <div className="set_line">
                    <span className="set_text">
                        <span>Model</span>
                        <small>
                            {setup.model === ""
                                ? "The loaded one, or the first on the list."
                                : "A small one is enough, and answers faster."}
                        </small>
                    </span>
                    <select className="set_select" aria-label="Model" value={setup.model}
                            onChange={(event) => {
                                setTried(undefined);
                                settle(setModel(event.target.value));
                            }}>
                        <option value="">Automatic</option>
                        {models.map((model) => <option key={model} value={model}>{model}</option>)}
                    </select>
                </div>
            </div>

            <Section title="Used by"/>
            <div className="set_card">
                <div className="set_line">
                    <span className="set_text">
                        <span>Sift</span>
                        <small>Guess a folder when the file's name gives none.</small>
                        {tally && <small>{tally}</small>}
                    </span>
                    <Switch on={setup.sift} label="Sift" onChange={(on) => settle(setSift(on))}/>
                </div>
            </div>

            <Section title="Try it"/>
            <div className="set_card">
                <div className="set_line">
                    <span className="set_text">
                        <span>Ask the model about a made-up file</span>
                        {tried === undefined && <small>Its answer and the time it took show here.</small>}
                        {tried === "asking" && <small>Asking…</small>}
                        {typeof tried === "object" && (
                            <small className={tried.good ? "set_good" : "set_warn"}>{tried.line}</small>
                        )}
                    </span>
                    <button className="set_btn" disabled={tried === "asking"} onClick={tryIt}>Try</button>
                </div>
            </div>
        </>
    );
}
