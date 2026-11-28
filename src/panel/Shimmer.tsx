import type {ReactNode} from "react";

import "./Shimmer.scss";

type Props = {
    children: ReactNode;
    className?: string;
};

/**
 * Text that says something is under way: it keeps its own colour, and a lighter band sweeps across it, again and
 * again. For a short line that waits on something. It is plain text for a screen reader, and it stays still for
 * someone who asked the system for less motion.
 *
 * From Jerry's site (jerrydev, components/Shimmer), with its pace: a sweep of 1.2 s, then 0.4 s of rest. The site's
 * version also keeps every shimmer in step with the clock. Shelf shows one at a time, so that part is left out.
 */
export default function Shimmer({children, className}: Props) {
    return <span className={className ? `shimmer ${className}` : "shimmer"}>{children}</span>;
}
