// Allocate matching letters to green tiles first, then to yellows from left to right.
// The five-bit mask records which answer positions have already been consumed.
export const places = [81, 27, 9, 3, 1];
export function feedback(guess, answer) {
    let greens = 0;
    let pattern = 0;
    for (let i = 0; i < 5; i++) {
        if (guess[i] === answer[i]) {
            greens |= 1 << i;
            pattern += 2 * places[i];
        }
    }
    let used = greens;
    for (let i = 0; i < 5; i++) {
        if (greens & (1 << i)) continue;
        for (let j = 0; j < 5; j++) {
            if (!(used & (1 << j)) && guess[i] === answer[j]) {
                used |= 1 << j;
                pattern += places[i];
                break;
            }
        }
    }
    return pattern;
}

export function hardHintFilter(guess, pattern) {
    const greens = [];
    const yellows = [];
    for (const [i, place] of places.entries()) {
        const tile = Math.floor(pattern / place) % 3;
        if (tile === 2) greens.push([i, guess[i]]);
        if (tile === 1) yellows.push(guess[i]);
    }
    return word => {
        // Reserve greens before checking the remaining letter copies.
        let used = 0;
        for (const [i, letter] of greens) {
            if (word[i] !== letter) return false;
            used |= 1 << i;
        }
        for (const letter of yellows) {
            let i = word.indexOf(letter);
            while (i !== -1 && (used & (1 << i))) i = word.indexOf(letter, i + 1);
            if (i === -1) return false;
            used |= 1 << i;
        }
        return true;
    };
}

export function colorMasks(prefix, answers) {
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

// IDs follow dictionary order, which also supplies the final alphabetical tiebreak.
export function createRanker(patternFor, narrowGuesses) {
    const memo = new Map();
    const seen = new Float64Array(243);
    let sequence = 0;
    function count(guess, targets) {
        sequence++;
        let patterns = 0;
        for (const target of targets) {
            const p = patternFor(guess, target);
            if (seen[p] !== sequence) {
                seen[p] = sequence;
                patterns++;
            }
        }
        return patterns;
    }

    function cost(guess, legal, targets) {
        const groups = new Map();
        let total = targets.length;
        for (const target of targets) {
            const pattern = patternFor(guess, target);
            if (pattern === 242) continue;
            if (!groups.has(pattern)) groups.set(pattern, []);
            groups.get(pattern).push(target);
        }
        for (const [pattern, group] of groups) {
            if (group.length === 1) {
                total++;
            } else {
                const next = narrowGuesses ? narrowGuesses(legal, guess, pattern) : legal;
                total += best(next, group);
            }
        }
        return total;
    }

    function best(legal, targets) {
        // Every remaining answer is a legal guess. A perfect split with a direct
        // hit attains the lower bound for all strategies restricted to that split.
        if (targets.some(w => count(w, targets) === targets.length)) return 2 * targets.length - 1;
        const key = targets.join(',') + (narrowGuesses ? '/' + legal.join(',') : '');
        if (memo.has(key)) return memo.get(key);
        let maximum = 0;
        const tied = [];
        for (const word of legal) {
            const patterns = count(word, targets);
            if (patterns === targets.length) return 2 * targets.length;
            if (patterns > maximum) {
                maximum = patterns;
                tied.length = 0;
            }
            if (patterns === maximum) tied.push(word);
        }
        let total = Infinity;
        for (const word of tied) total = Math.min(total, cost(word, legal, targets));
        memo.set(key, total);
        return total;
    }

    return (guesses, answers, limit) => {
        if (!answers.length) return [];
        // Rank the entire cutoff tie before choosing the requested shortlist.
        const ranked = guesses.map(id => ({id, patterns: count(id, answers)}));
        ranked.sort((a, b) => b.patterns - a.patterns);
        const cutoff = ranked[Math.min(limit, ranked.length) - 1].patterns;
        const rows = [];
        for (const {id, patterns} of ranked) {
            if (patterns < cutoff) break;
            rows.push({id, patterns, mean: cost(id, guesses, answers) / answers.length});
        }
        rows.sort((a, b) => b.patterns - a.patterns || a.mean - b.mean || a.id - b.id);
        return rows.slice(0, limit);
    };
}

export function rankGuesses(guesses, answers, patternFor, narrowGuesses) {
    return createRanker(patternFor, narrowGuesses)(guesses, answers, 20);
}

export function suggestions(guesses, answers, hard) {
    const ids = new Map(guesses.map((word, index) => [word, index]));
    const rows = rankGuesses([...ids.values()], answers.map(word => ids.get(word)),
        (guess, answer) => feedback(guesses[guess], guesses[answer]),
        hard ? (legal, guess, pattern) => {
            const allows = hardHintFilter(guesses[guess], pattern);
            return legal.filter(id => allows(guesses[id]));
        } : null);
    return rows.map(({id, patterns, mean}) => ({word: guesses[id], patterns, mean}));
}

export function dictionarySignature(words, short) {
    let signature = 2166136261;
    for (const c of words.join('') + '|' + short.join('')) {
        signature = Math.imul(signature ^ c.charCodeAt(0), 16777619) >>> 0;
    }
    return signature;
}
