export async function loadSolver(onRow, onBuildProgress = () => {}, onCandidate = () => {}) {
    const url = new URL('./solver.wasm', import.meta.url);
    const response = await fetch(url);
    if (!response.ok) throw Error('Could not load the WebAssembly solver.');
    const {instance} = await WebAssembly.instantiate(await response.arrayBuffer(), {env:{
        row, candidate:(id, patterns) => onCandidate({word:words[id], patterns}),
        build_progress:onBuildProgress, restore_patterns:restorePatterns
    }});
    const wasm = instance.exports;

    // Each word occupies five contiguous ASCII bytes in dictionary order.
    const count = wasm.word_count();
    const bytes = new Uint8Array(wasm.memory.buffer, wasm.word_bytes(), 5 * count);
    const words = new TextDecoder().decode(bytes).match(/.{5}/g);
    const ids = new Map(words.map((word, id) => [word, id]));
    const shortCount = wasm.short_count();
    const isShort = word => ids.get(word) < shortCount;
    let snapshot;

    // Reacquire the memory view after Rust allocates the table and may grow memory.
    function restorePatterns(pointer, length) {
        new Uint8Array(wasm.memory.buffer, pointer, length).set(new Uint8Array(snapshot));
    }
    function prepare(saved) {
        const length = count * count;
        if (saved === undefined) {
            const pointer = wasm.prepare(false);
            return wasm.memory.buffer.slice(pointer, pointer + length);
        }
        if (saved.byteLength !== length) throw Error('Invalid feedback table snapshot.');
        snapshot = saved;
        try {
            wasm.prepare(true);
        } finally {
            snapshot = undefined;
        }
    }

    function row(id, pointer, length, preview, fallback) {
        const counts = Array.from(new Uint32Array(wasm.memory.buffer, pointer, length));
        onRow({word:words[id], counts}, Boolean(preview), Boolean(fallback));
    }
    function feedback(guess, answer) {
        let packed = 0;
        for (let i = 0; i < 5; i++) {
            const letter = guess[i] === '-' ? 31 : guess.charCodeAt(i) - 97;
            packed |= letter << (5 * i);
        }
        return wasm.pattern(packed, ids.get(answer));
    }
    function filterAnswers(guess, pattern, answers) {
        const id = ids.get(guess);
        const mask = wasm.letter_screen(id, pattern);
        const required = Number(mask & 0x3ffffffn);
        const forbidden = Number(mask >> 26n);
        return answers.filter(word => wasm.matches_clue(id, pattern, ids.get(word), required, forbidden));
    }
    // These values match the mode tags in the WebAssembly entry point.
    const modeTags = {normal:0, hard:1, strict:2};
    const metricTags = {minlong:0, maxshort:1, minmean:2, shortwins:3};
    function suggest({clues, pool, mode, metric, thinkingTime, suggestions, proposed, effort = 0}) {
        for (const {word, pattern} of clues) wasm.clue(ids.get(word), pattern);
        const plan = wasm.suggest(pool === 'short', pool === 'long', modeTags[mode], metricTags[metric], thinkingTime,
            suggestions, ids.get(proposed) ?? count, effort);
        return {fallback:Boolean(plan & 1), effort:plan >>> 1};
    }
    return {words, isShort, feedback, filterAnswers, suggest, advance:wasm.advance, prepare};
}

export const places = [81, 27, 9, 3, 1];
export function colorMasks(prefix, answers, feedback) {
    const masks = new Array(prefix.length).fill(0);
    for (const answer of answers) {
        // Future greens can consume a duplicate needed for a yellow in the prefix.
        // Matching every remaining position and matching none give both extremes.
        const high = feedback(prefix.padEnd(5, '-'), answer);
        const low = prefix.length === 5 ? high : feedback(prefix + answer.slice(prefix.length), answer);
        for (let i = 0; i < prefix.length; i++) {
            masks[i] |= 1 << (Math.floor(high / places[i]) % 3);
            masks[i] |= 1 << (Math.floor(low / places[i]) % 3);
        }
    }
    return masks;
}
