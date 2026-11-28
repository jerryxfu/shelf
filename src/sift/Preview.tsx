import {useEffect, useRef, useState} from "react";
import {File} from "lucide-react";

import {previewOf} from "./api.ts";

type Props = {
    /** The file's name in the watched folder. */
    name: string;
    /** When it arrived. With the name, it tells this file from a later one of the same name. */
    arrived: number;
};

/**
 * The pictures asked for so far, by file. A picture is asked for once, however often its row is drawn again. They
 * are let go with the page, which goes each time the panel is hidden.
 */
const pictures = new Map<string, Promise<string>>();

function pictureOf(name: string, arrived: number): Promise<string> {
    const key = `${arrived}/${name}`;
    let picture = pictures.get(key);
    if (!picture) {
        picture = previewOf(name, window.devicePixelRatio)
            .then((png) => URL.createObjectURL(new Blob([png], {type: "image/png"})));
        pictures.set(key, picture);
    }
    return picture;
}

/**
 * A file's picture as Finder shows it: the first page of a PDF, the picture itself, the icon of the file's kind.
 * A plain drawn icon until it comes, and where the system gives none.
 *
 * The picture is asked for when the row comes into view, so that a long list of older downloads asks for the few
 * rows that show and not for hundreds at once.
 */
export default function Preview({name, arrived}: Props) {
    const [url, setUrl] = useState<string>();
    const box = useRef<HTMLSpanElement>(null);

    useEffect(() => {
        const element = box.current;
        if (!element) return;
        let current = true;
        const watcher = new IntersectionObserver((entries) => {
            if (!entries.some((entry) => entry.isIntersecting)) return;
            watcher.disconnect();
            // No picture: the drawn icon stays.
            pictureOf(name, arrived).then((url) => current && setUrl(url), () => undefined);
        });
        watcher.observe(element);
        return () => {
            current = false;
            watcher.disconnect();
        };
    }, [name, arrived]);

    return (
        <span className="sift_preview" ref={box} aria-hidden>
            {url ? <img src={url} alt="" draggable={false}/> : <File size={26} strokeWidth={1.25}/>}
        </span>
    );
}
