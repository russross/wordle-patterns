import {createRanker, feedback, hardHintFilter} from './solver.js';

function compare(left, right) {
    if (left.length !== right.length) return left.length - right.length;
    for (let i = left.length - 1; i >= 0; i--) {
        if (left[i] !== right[i]) return left[i] - right[i];
    }
    return 0;
}

export const DEFAULT_EFFORT = 12;

export function tailSuggestion(words, answers, hard, effort = DEFAULT_EFFORT) {
    if (!answers.length) return null;
    const ids = new Map(words.map((word, i) => [word, i]));
    const patternFor = (guess, answer) => feedback(words[guess], words[answer]);
    const narrow = hard ? (legal, guess, pattern) => {
        const allows = hardHintFilter(words[guess], pattern);
        return legal.filter(id => allows(words[id]));
    } : null;
    const rank = createRanker(patternFor, narrow);
    const memo = new Map();

    function choose(legal, targets) {
        if (targets.length === 1) return {id: targets[0], counts: [1]};
        const key = targets.join(',') + (narrow ? '/' + legal.join(',') : '');
        if (memo.has(key)) return memo.get(key);

        const guesses = rank(legal, targets, effort);
        let best;
        for (const {id: guess, patterns} of guesses) {
            if (patterns === 1) continue;
            const groups = new Map();
            for (const answer of targets) {
                const pattern = patternFor(guess, answer);
                if (!groups.has(pattern)) groups.set(pattern, []);
                groups.get(pattern).push(answer);
            }
            const counts = [groups.get(242)?.length ?? 0];
            groups.delete(242);
            const branches = [...groups].sort(([p, a], [q, b]) => b.length - a.length || p - q);
            let pruned = false;
            for (const [pattern, group] of branches) {
                const child = group.length === 1 ? [1] :
                    choose(narrow ? narrow(legal, guess, pattern) : legal, group).counts;
                for (const [i, count] of child.entries()) counts[i + 1] = (counts[i + 1] ?? 0) + count;
                // Other branches can only add counts, so a strictly worse tail stays worse.
                if (best && compare(counts, best.counts) > 0) {
                    pruned = true;
                    break;
                }
            }
            if (pruned) continue;
            const order = best ? compare(counts, best.counts) : -1;
            if (order < 0 || (order === 0 && guess < best.id)) best = {id: guess, counts};
        }
        memo.set(key, best);
        return best;
    }

    const {id, counts} = choose([...ids.values()], answers.map(word => ids.get(word)));
    return {word: words[id], counts};
}
