import {useEffect, useRef, useState} from "react";

/** Starts watching an element that stands for a file. Gives what stops watching it. */
export type Watch = (element: Element, name: string) => () => void;

/** How long the view must stay as it is before it is said, in milliseconds: a scroll passes many cards. */
const SETTLED = 150;

/**
 * Follows which cards are in view, by the names of their files. `changed` gets the names once the view has stayed
 * the same for a moment. `watch` goes to each card. `again` has `changed` called once more, for when what the cards
 * show is new and the view is not.
 */
export function useInView(changed: (names: ReadonlySet<string>) => void): {watch: Watch; again(): void} {
    const latest = useRef(changed);
    useEffect(() => {
        latest.current = changed;
    });

    const [view] = useState(() => {
        const names = new Map<Element, string>();
        const inView = new Set<string>();
        let timer: number | undefined;
        const again = () => {
            clearTimeout(timer);
            timer = window.setTimeout(() => latest.current(inView), SETTLED);
        };
        const watcher = new IntersectionObserver((entries) => {
            for (const entry of entries) {
                const name = names.get(entry.target);
                if (name === undefined) continue;
                if (entry.isIntersecting) inView.add(name);
                else inView.delete(name);
            }
            again();
        });
        const watch: Watch = (element, name) => {
            names.set(element, name);
            watcher.observe(element);
            return () => {
                watcher.unobserve(element);
                names.delete(element);
                inView.delete(name);
                again();
            };
        };
        const end = () => {
            clearTimeout(timer);
            watcher.disconnect();
        };
        return {watch, again, end};
    });
    useEffect(() => view.end, [view]);

    return view;
}
