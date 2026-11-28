import {createRanker, feedback, hardHintFilter} from './solver.js';

function compare(left, right) {
    if (left.length !== right.length) return left.length - right.length;
    for (let i = left.length - 1; i >= 0; i--) {
        if (left[i] !== right[i]) return left[i] - right[i];
    }
    return 0;
}

export function tailSuggestion(words, answers, hard, {shortlist = 4, exhaustiveGuessesBelow = 128}) {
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

        const exhaustive = legal.length < exhaustiveGuessesBelow;
        if (exhaustive) {
            // A direct hit that separates every other answer reaches the absolute lower bound.
            const id = targets.find(guess =>
                new Set(targets.map(answer => patternFor(guess, answer))).size === targets.length);
            if (id !== undefined) {
                const result = {id, counts: [1, targets.length - 1]};
                memo.set(key, result);
                return result;
            }
        }

        const guesses = exhaustive ? legal : rank(legal, targets, shortlist).map(row => row.id);
        let best;
        for (const guess of guesses) {
            const groups = new Map();
            for (const answer of targets) {
                const pattern = patternFor(guess, answer);
                if (!groups.has(pattern)) groups.set(pattern, []);
                groups.get(pattern).push(answer);
            }
            if (groups.size === 1) continue;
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
