export async function loadSolver(onRow, onBuildProgress = () => {}, onCandidate = () => {}) {
    const url = new URL('./solver.wasm', import.meta.url);
    const response = await fetch(url);
    if (!response.ok) throw Error('Could not load the WebAssembly solver.');
    const {instance} = await WebAssembly.instantiate(await response.arrayBuffer(), {env:{row, candidate:(id, patterns) => onCandidate({word:words[id], patterns}), build_progress:onBuildProgress}});
    const wasm = instance.exports;

    // Each word occupies five contiguous ASCII bytes in dictionary order.
    const count = wasm.word_count();
    const bytes = new Uint8Array(wasm.memory.buffer, wasm.word_bytes(), 5 * count);
    const words = new TextDecoder().decode(bytes).match(/.{5}/g);
    const ids = new Map(words.map((word, id) => [word, id]));
    const short = new Set(words.filter((_, id) => wasm.is_short(id)));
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
    function suggest({clues, pool, hard, effort}) {
        for (const {word, pattern} of clues) wasm.clue(ids.get(word), pattern);
        return Boolean(wasm.suggest(pool === 'short', pool === 'long', hard, effort));
    }
    return {words, short, feedback, filterAnswers, suggest, advance:wasm.advance, cancel:wasm.cancel, prepare:wasm.prepare};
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

export function dictionarySignature(words, short) {
    let signature = 2166136261;
    for (const c of words.join('') + '|' + short.join('')) {
        signature = Math.imul(signature ^ c.charCodeAt(0), 16777619) >>> 0;
    }
    return signature;
}
