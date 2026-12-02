export function compareHistograms(left, right, metric, turns) {
    // Each histogram covers the same number of targets.
    if (metric === 'minmean') {
        const total = counts => counts.reduce((sum, n, i) => sum + (i + 1) * n, 0);
        return total(left) - total(right);
    }
    const length = Math.max(left.length, right.length);
    const late = Math.max(0, 6 - turns);
    const difference = i => (left[i] ?? 0) - (right[i] ?? 0);
    if (metric === 'maxshort' || (metric === 'shortwins' && length <= late)) {
        for (let i = 1; i < length; i++) {
            if (difference(i)) return -difference(i);
        }
    } else {
        const first = metric === 'shortwins' ? late : 0;
        for (let i = length - 1; i >= first; i--) {
            if (difference(i)) return difference(i);
        }
    }
    return 0;
}
