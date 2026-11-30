import {useEffect, useState} from "react";

import {clearStored, readStorage, showStorage, type Storage} from "./api.ts";
import {Section, Title} from "./controls.tsx";
import {formatSize} from "../format.ts";
import {fileManager} from "../platform.ts";

type Props = {
    /** Changes each time the window comes to the front: the files are read again. */
    looks: number;
    /** A file was cleared: the dot in the sidebar may have to go. */
    onChanged(): void;
};

/** Shelf's own files: what each is, how big it is, and a way to clear the two that grow. */
export default function StoragePage({looks, onChanged}: Props) {
    const [storage, setStorage] = useState<Storage | null>(null);
    // The file whose Clear was clicked, by name: its warning shows, with the button that really clears.
    const [asking, setAsking] = useState<string>();
    const [note, setNote] = useState<string>();

    useEffect(() => {
        readStorage().then(setStorage, (error: unknown) => setNote(String(error)));
    }, [looks]);

    if (!storage) return <Title>Storage</Title>;

    const clear = (file: string) => {
        setAsking(undefined);
        clearStored(file).then((next) => {
            setNote(undefined);
            setStorage(next);
            onChanged();
        }, (error: unknown) => {
            setNote(String(error));
            readStorage().then(setStorage, console.error);
        });
    };
    const total = storage.files.reduce((sum, file) => sum + file.size, 0);
    const sizeOf = (bytes: number) => (bytes === 0 ? "Empty" : formatSize(bytes));

    return (
        <>
            <Title>Storage</Title>
            {note && <p className="set_note">{note}</p>}

            <Section title="Shelf's own files" aside={`${sizeOf(total)} in all`}>
                <button className="set_btn set_btn--plain" onClick={() => showStorage().catch((error: unknown) => setNote(String(error)))}>
                    Show in {fileManager}
                </button>
            </Section>
            <div className="set_card">
                {storage.files.map((file) => (
                    <div key={file.file} className="set_rows">
                        <div className="set_line">
                            <span className="set_text">
                                <span>{file.title}</span>
                                <small>{file.about}{file.size > 0 && file.detail && ` ${file.detail}.`}</small>
                            </span>
                            <span className={file.large ? "set_size set_size--warn" : "set_size"}>{sizeOf(file.size)}</span>
                            {file.warning !== null && (
                                <button className="set_btn" disabled={file.size === 0}
                                        onClick={() => setAsking(asking === file.file ? undefined : file.file)}>
                                    Clear…
                                </button>
                            )}
                        </div>
                        {file.large && asking !== file.file && (
                            <div className="set_line set_line--note set_line--warn">
                                <span className="set_text">This file has grown large. Clear it to free the space.</span>
                            </div>
                        )}
                        {asking === file.file && (
                            <div className="set_line set_line--note set_line--danger">
                                <span className="set_text">{file.warning}</span>
                                <button className="set_btn set_btn--plain" onClick={() => setAsking(undefined)}>
                                    Cancel
                                </button>
                                <button className="set_btn set_btn--danger" onClick={() => clear(file.file)}>
                                    Clear
                                </button>
                            </div>
                        )}
                    </div>
                ))}
            </div>
            <p className="set_hint">They are in {storage.folder}. Nothing here touches your own files.</p>
        </>
    );
}
