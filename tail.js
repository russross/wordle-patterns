export function compareHistograms(left, right, metric, turns) {
    // Each histogram covers the same number of targets.
    if (metric === 'minmean') {
        const total = counts => counts.reduce((sum, n, i) => sum + (i + 1) * n, 0);
        return total(left) - total(right);
    }
    const length = Math.max(left.length, right.length);
    const late = Math.max(0, 6 - turns);
    const difference = i => (left[i] ?? 0) - (right[i] ?? 0);
    if (metric === 'shortwins') {
        // Count all games beyond turn six before comparing shorter games.
        let losses = 0;
        for (let i = late; i < length; i++) losses += difference(i);
        if (losses) return losses;
    }
    if (metric === 'maxshort' || metric === 'shortwins') {
        // Equal cumulative totals through turn two leave later bins
        // to decide the ranking, with immediate wins breaking a full tie.
        const withinTwo = difference(0) + difference(1);
        if (withinTwo) return -withinTwo;
        for (let i = 2; i < length; i++) {
            if (difference(i)) return -difference(i);
        }
        return -difference(0);
    } else {
        for (let i = length - 1; i >= 0; i--) {
            if (difference(i)) return difference(i);
        }
    }
    return 0;
}
