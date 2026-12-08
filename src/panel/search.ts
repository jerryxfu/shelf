// The search of the panel and of the settings window: which names match what is typed, and which letters of a name
// to mark. Plain functions with no page in them, so that `pnpm test` can run them (search.test.ts).
//
// Case and accents do not count, as in Sift's own name matching in the core (`fold` in order.rs). What is typed is
// cut into words at spaces. A name matches when it has every word, anywhere, in any order.

/** A piece of a name: its text and, when it is to be marked, the number of the word it matches, from 0. */
export type Piece = {text: string; word?: number};

/** One letter in small, without its accent: `É` gives `e`. An accent stored as a mark of its own gives nothing. */
function fold(letter: string): string {
    const plain = letter.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
    if (plain === "œ") return "oe";
    if (plain === "æ") return "ae";
    return plain;
}

/** The words of what was typed, folded. */
export function wordsOf(typed: string): string[] {
    return [...typed].map(fold).join("").split(/\s+/).filter(Boolean);
}

/**
 * A name cut into pieces, the parts that match a word marked with that word's number. `null` when a word is not in
 * the name: the name does not match. Every place a word is found at is marked. Where two words are found over the
 * same letters, the letters are the earlier word's.
 *
 * With `some`, a word that is not in the name is passed over: for a text that is one of several a line is made of,
 * where the other words are in another.
 */
export function piecesOf(name: string, words: readonly string[], some = false): Piece[] | null {
    // The name folded, and for each folded letter the place in the name of the letter it comes from. The two are
    // not the same length: an accent stored after its letter folds to nothing, and `œ` to two letters.
    let plain = "";
    const from: number[] = [];
    let at = 0;
    for (const letter of name) {
        const folded = fold(letter);
        plain += folded;
        for (let i = 0; i < folded.length; i++) from.push(at);
        at += letter.length;
    }

    // For each place in the name, the word that marks it, or -1.
    const marks = new Array<number>(name.length).fill(-1);
    for (const [number, word] of words.entries()) {
        let found = plain.indexOf(word);
        if (found < 0 && !some) return null;
        while (found >= 0) {
            // The mark ends where the next letter of the name starts: an accent stored after the last letter is in
            // it, and so is the whole of a letter that folds to two.
            let next = found + word.length;
            while (next < plain.length && from[next] === from[next - 1]) next++;
            const end = next < plain.length ? from[next]! : name.length;
            for (let i = from[found]!; i < end; i++) {
                if (marks[i]! < 0) marks[i] = number;
            }
            found = plain.indexOf(word, found + word.length);
        }
    }

    const pieces: Piece[] = [];
    let start = 0;
    for (let i = 1; i <= name.length; i++) {
        if (i < name.length && marks[i] === marks[start]) continue;
        const text = name.slice(start, i);
        pieces.push(marks[start]! < 0 ? {text} : {text, word: marks[start]});
        start = i;
    }
    return pieces;
}

/** Whether a name has every word. With no word, every name does. */
export const matches = (name: string, words: readonly string[]) => piecesOf(name, words) !== null;
