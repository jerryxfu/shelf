import {useEffect, useRef, useState} from "react";
import {File, Folder} from "lucide-react";

type Props = {
    /**
     * What tells this file from any other in the panel, such as `sift/<arrived>/<name>`. A picture is asked for
     * once per id.
     */
    id: string;
    /** Asks the core for the picture, as the bytes of a PNG. `scale` is the screen's pixels per point. */
    ask(scale: number): Promise<ArrayBuffer>;
    /** Whether it is a folder: the drawn icon is then a folder. */
    folder?: boolean;
};

/**
 * The pictures asked for so far, by id. A picture is asked for once, however often its row is drawn again. They
 * are let go with the page, which goes each time the panel is hidden.
 */
const pictures = new Map<string, Promise<string>>();

function pictureOf(id: string, ask: Props["ask"]): Promise<string> {
    let picture = pictures.get(id);
    if (!picture) {
        picture = ask(window.devicePixelRatio)
            .then((png) => URL.createObjectURL(new Blob([png], {type: "image/png"})));
        pictures.set(id, picture);
    }
    return picture;
}

/**
 * A file's picture as Finder shows it: the first page of a PDF, the picture itself, the icon of the file's kind.
 * A plain drawn icon until it comes, and where the system gives none. Sift's cards and the shelf's rows share it.
 *
 * The picture is asked for when the row comes into view, so that a long list asks for the few rows that show and
 * not for hundreds at once.
 */
export default function Preview({id, ask, folder = false}: Props) {
    // The picture, with the id it is for: a row that gets another id shows the drawn icon until its own comes.
    const [shown, setShown] = useState<{id: string; url: string}>();
    const box = useRef<HTMLSpanElement>(null);
    // The latest `ask`, for the watcher below: it is a new function at each draw, and must not start it again.
    const asks = useRef(ask);
    useEffect(() => {
        asks.current = ask;
    });

    useEffect(() => {
        const element = box.current;
        if (!element) return;
        let current = true;
        const watcher = new IntersectionObserver((entries) => {
            if (!entries.some((entry) => entry.isIntersecting)) return;
            watcher.disconnect();
            // No picture: the drawn icon stays.
            pictureOf(id, (scale) => asks.current(scale))
                .then((url) => current && setShown({id, url}), () => undefined);
        });
        watcher.observe(element);
        return () => {
            current = false;
            watcher.disconnect();
        };
    }, [id]);

    const Icon = folder ? Folder : File;
    return (
        <span className="panel_preview" ref={box} aria-hidden>
            {shown?.id === id
                ? <img src={shown.url} alt="" draggable={false}/>
                : <Icon size={26} strokeWidth={1.25}/>}
        </span>
    );
}
