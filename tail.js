export function compareHistograms(left, right) {
    if (left.length !== right.length) return left.length - right.length;
    for (let i = left.length - 1; i >= 0; i--) {
        if (left[i] !== right[i]) return left[i] - right[i];
    }
    return 0;
}

export const DEFAULT_EFFORT = 12;
