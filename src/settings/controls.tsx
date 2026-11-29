// The small pieces the settings pages share.

import type {ReactNode} from "react";

import {showStorage} from "./api.ts";
import {fileManager} from "../platform.ts";

type SwitchProps = {
    on: boolean;
    /** What it switches, for a screen reader. */
    label: string;
    onChange(on: boolean): void;
};

export function Switch({on, label, onChange}: SwitchProps) {
    return (
        <button className="set_switch" role="switch" aria-checked={on} aria-label={label}
                onClick={() => onChange(!on)}/>
    );
}

type ChoiceProps<T> = {
    /** The choices, in the order to show them. */
    options: {value: T; label: string}[];
    value: T;
    small?: boolean;
    /** What is chosen here, as a tooltip. */
    title?: string;
    onChange(value: T): void;
};

/** A few choices side by side, one of them pressed in. */
export function Choice<T extends string | number | boolean>({options, value, small, title, onChange}: ChoiceProps<T>) {
    return (
        <span className={small ? "set_seg set_seg--small" : "set_seg"} title={title}>
            {options.map((option) => (
                <button key={String(option.value)} aria-pressed={option.value === value}
                        onClick={() => option.value !== value && onChange(option.value)}>
                    {option.label}
                </button>
            ))}
        </span>
    );
}

/** A heading over a card, with what goes at its right end. */
export function Section({title, aside, children}: {title: string; aside?: string; children?: ReactNode}) {
    return (
        <div className="set_sect">
            <h3>{title}{aside && <small>{aside}</small>}</h3>
            {children}
        </div>
    );
}

/** The page's name, at its top. On macOS it also moves the window, as a title bar would. */
export function Title({children}: {children: string}) {
    return <h2 className="set_title" data-tauri-drag-region>{children}</h2>;
}

/**
 * What is wrong with the settings file, when it cannot be read. It takes the place of what the page would set:
 * nothing can be changed until the file is fixed by hand, and the button shows where the file is.
 */
export function Problem({text}: {text: string}) {
    return (
        <div className="set_card set_problem">
            <div className="set_line set_line--note set_line--warn">
                <span className="set_text">
                    {text} Nothing can be changed here until the file is fixed.
                </span>
                <button className="set_btn set_btn--plain" onClick={() => showStorage().catch(console.error)}>
                    Show in {fileManager}
                </button>
            </div>
        </div>
    );
}
