import {createRanker, feedback, hardHintFilter} from './solver.js';

export function compareHistograms(left, right) {
    if (left.length !== right.length) return left.length - right.length;
    for (let i = left.length - 1; i >= 0; i--) {
        if (left[i] !== right[i]) return left[i] - right[i];
    }
    return 0;
}

export const DEFAULT_EFFORT = 12;

export function tailSuggestions(words, answers, hard, effort = DEFAULT_EFFORT, progress) {
    if (!answers.length) return [];
    if (answers.length === 1) return [{word: answers[0], counts: [1]}];
    const ids = new Map(words.map((word, i) => [word, i]));
    const patternFor = (guess, answer) => feedback(words[guess], words[answer]);
    const narrow = hard ? (legal, guess, pattern) => {
        const allows = hardHintFilter(words[guess], pattern);
        return legal.filter(id => allows(words[id]));
    } : null;
    const rank = createRanker(patternFor, narrow);
    const memo = new Map();
    const baselineMemo = new Map();

    function choose(legal, targets, baseline) {
        if (targets.length === 1) return {id: targets[0], counts: [1]};
        const cache = baseline ? baselineMemo : memo;
        const key = targets.join(',') + (narrow ? '/' + legal.join(',') : '');
        if (cache.has(key)) return cache.get(key);

        let best;
        for (const {id, patterns} of rank(legal, targets, baseline ? 1 : effort)) {
            if (patterns === 1) continue;
            const counts = evaluate(legal, targets, id, baseline, best);
            if (!counts) continue;
            const order = best ? compareHistograms(counts, best.counts) : -1;
            if (order < 0 || (order === 0 && id < best.id)) best = {id, counts};
        }
        cache.set(key, best);
        return best;
    }

    function evaluate(legal, targets, guess, baseline, best) {
        const groups = new Map();
        for (const answer of targets) {
            const pattern = patternFor(guess, answer);
            if (!groups.has(pattern)) groups.set(pattern, []);
            groups.get(pattern).push(answer);
        }
        const counts = [groups.get(242)?.length ?? 0];
        groups.delete(242);

        // Other branches can only add counts, so a strictly worse tail stays worse.
        const branches = [...groups].sort(([p, a], [q, b]) => b.length - a.length || p - q);
        for (const [pattern, group] of branches) {
            const child = group.length === 1 ? [1] :
                choose(narrow ? narrow(legal, guess, pattern) : legal, group, baseline).counts;
            for (const [i, count] of child.entries()) counts[i + 1] = (counts[i + 1] ?? 0) + count;
            if (best && compareHistograms(counts, best.counts) > 0) return null;
        }
        return counts;
    }

    // Rerank the effort shortlist and fill the remaining rows in baseline order.
    const legal = [...ids.values()];
    const targets = answers.map(word => ids.get(word));
    const limit = Math.min(20, targets.length);
    const candidates = rank(legal, targets, Math.max(effort, limit));
    const rows = [];
    for (const {id, patterns} of candidates.slice(0, effort)) {
        if (patterns === 1) continue;
        const counts = evaluate(legal, targets, id, false);
        rows.push({id, counts});
        progress?.({word: words[id], counts});
    }
    rows.sort((a, b) => compareHistograms(a.counts, b.counts) || a.id - b.id);
    for (const {id, patterns} of candidates.slice(effort)) {
        if (rows.length >= limit) break;
        if (patterns === 1) continue;
        rows.push({id, counts: evaluate(legal, targets, id, true)});
    }
    return rows.slice(0, limit).map(({id, counts}) => ({word: words[id], counts}));
}
