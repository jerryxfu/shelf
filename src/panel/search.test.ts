// Run with `pnpm test`: Node runs it as it is, with no library.

import assert from "node:assert/strict";
import {test} from "node:test";

import {matches, piecesOf, wordsOf} from "./search.ts";

/** A name with its marks written out: `[0:Labo] 4 - pendule.[1:pdf]`. */
const marked = (name: string, typed: string) => (
    piecesOf(name, wordsOf(typed))?.map(({text, word}) => (word === undefined ? text : `[${word}:${text}]`)).join("")
);

test("every word must be there, anywhere, in any order", () => {
    assert.equal(matches("Labo 4 - pendule.pdf", wordsOf("pdf labo")), true);
    assert.equal(matches("Labo 4 - pendule.pdf", wordsOf("  end   ab ")), true);
    assert.equal(matches("Labo 4 - pendule.pdf", wordsOf("labo docx")), false);
    assert.equal(matches("Formules.pdf", wordsOf("")), true);
});

test("case and accents do not count, typed or in the name", () => {
    assert.equal(marked("Résumé de lecture.docx", "RESUME"), "[0:Résumé] de lecture.docx");
    assert.equal(marked("resume.docx", "Résumé"), "[0:resume].docx");
    // As macOS often writes a name: the accent is a mark of its own after the letter. It stays with its letter.
    assert.equal(marked("Résumé.docx", "resume"), "[0:Résumé].docx");
    assert.equal(marked("Résumé.docx", "re sum"), "[0:Ré][1:sum]é.docx");
    assert.equal(marked("Œuvres.pdf", "o"), "[0:Œ]uvres.pdf");
});

test("each word marks every place it is found at, and the earlier word keeps a shared letter", () => {
    assert.equal(marked("Labo 4 - pendule.pdf", "labo pdf"), "[0:Labo] 4 - pendule.[1:pdf]");
    assert.equal(marked("Macbeth - act 3.pptx", "a"), "M[0:a]cbeth - [0:a]ct 3.pptx");
    assert.equal(marked("Macbeth.pptx", "mac acb"), "[0:Mac][1:b]eth.pptx");
    assert.equal(marked("budget.xlsx", ""), "budget.xlsx");
    assert.equal(marked("budget.xlsx", "zzz"), undefined);
});

test("with `some`, a word that is not there is passed over, and the others keep their numbers", () => {
    const some = piecesOf("Notify me when a download has a guess", wordsOf("hidden guess"), true);
    assert.deepEqual(some, [{text: "Notify me when a download has a "}, {text: "guess", word: 1}]);
    assert.deepEqual(piecesOf("Taxes", wordsOf("invoice"), true), [{text: "Taxes"}]);
});
