import {useRef, useState} from "react";
import {Check, X} from "lucide-react";

type Props = {
    /** The name as it is now. Empty for a group that has none of its own yet. */
    name: string;
    /** The field is done, with what was typed: Enter, the check, or a click elsewhere. */
    onKeep(name: string): void;
    /** The field is done without what was typed: Escape, or the X. */
    onDrop(): void;
};

/**
 * The field a group's name is typed into, with a check and an X. Enter and the check keep the name. Escape and the
 * X drop it. A click elsewhere keeps it. What an empty name means is the caller's to say.
 */
export default function NameField({name, onKeep, onDrop}: Props) {
    const [draft, setDraft] = useState(name);
    // Set once the field has said how it ended: taking it away can count as leaving it, which would keep the name
    // a second time, or keep one that was dropped.
    const done = useRef(false);

    const end = (keep: boolean) => {
        if (done.current) return;
        done.current = true;
        if (keep) onKeep(draft.trim());
        else onDrop();
    };

    return (
        <>
            <input className="shelf_field" autoFocus value={draft} placeholder="Name of the group" maxLength={40}
                   spellCheck={false} aria-label="Name of the group"
                   onFocus={(event) => event.currentTarget.select()}
                   onChange={(event) => setDraft(event.target.value)}
                   onBlur={() => end(true)}
                   onKeyDown={(event) => {
                       if (event.key === "Enter") end(true);
                       if (event.key === "Escape") end(false);
                   }}/>
            {/* Pressing one does not take the keyboard from the field: leaving the field keeps the name. */}
            <button className="panel_button" onMouseDown={(event) => event.preventDefault()}
                    onClick={() => end(true)} aria-label="Keep the name" title="Keep (Enter)">
                <Check size={13} aria-hidden/>
            </button>
            <button className="panel_button" onMouseDown={(event) => event.preventDefault()}
                    onClick={() => end(false)} aria-label="Cancel" title="Cancel (Esc)">
                <X size={13} aria-hidden/>
            </button>
        </>
    );
}
