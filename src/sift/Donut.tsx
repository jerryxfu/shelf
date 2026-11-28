/** One part of the donut. */
export type Part = {
    /** What tells this part from the others. Two folders can have the same name. */
    key: string;
    /** What the part is called next to the donut, such as a folder's name. */
    label: string;
    /** How many files. */
    count: number;
    /** A CSS colour. */
    colour: string;
};

type Props = {
    parts: Part[];
};

// In the drawing's own units: a square of 44, a ring of radius 17 and width 6.
const SIDE = 44;
const RADIUS = 17;
const AROUND = 2 * Math.PI * RADIUS;
/** The room left between two parts. */
const GAP = 1.2;

/** A ring cut into parts, each as long as its share of the files, with the total in the middle. */
export default function Donut({parts}: Props) {
    const total = parts.reduce((sum, part) => sum + part.count, 0);
    let from = 0;

    return (
        <svg className="sift_donut" viewBox={`0 0 ${SIDE} ${SIDE}`} aria-hidden>
            {/* A ring starts at three o'clock. Turned a quarter back, it starts at the top. */}
            <g transform={`rotate(-90 ${SIDE / 2} ${SIDE / 2})`}>
                {parts.map((part) => {
                    const length = (part.count / total) * AROUND;
                    // A dash as long as the part, then a gap longer than the rest of the ring: one arc.
                    const gap = parts.length > 1 ? Math.min(GAP, length / 2) : 0;
                    const arc = (
                        <circle key={part.key} cx={SIDE / 2} cy={SIDE / 2} r={RADIUS} fill="none"
                                stroke={part.colour} strokeWidth={6}
                                strokeDasharray={`${length - gap} ${AROUND}`} strokeDashoffset={-from}/>
                    );
                    from += length;
                    return arc;
                })}
            </g>
            <text x={SIDE / 2} y={26} textAnchor="middle">{total}</text>
        </svg>
    );
}
