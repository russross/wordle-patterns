import {hardHintFilter} from './solver.js';
import {tailSuggestions} from './tail.js';

// Each job owns one worker. A new board or option selection cancels the old job.
self.onmessage = ({data}) => {
    const {pool, survivors} = data;
    const short = survivors.filter(word => data.short.has(word));
    // Recorded rows constrain hard-mode probes independently of answer survival.
    let base = data.words;
    if (data.hard) {
        for (const {word, pattern} of data.clues) {
            base = base.filter(hardHintFilter(word, pattern));
        }
    }
    const guesses = pool === 'short' ? base.filter(word => data.short.has(word)) : base;
    const fallback = pool === 'mixed' && !short.length;
    const answers = pool === 'long' || fallback ? survivors : short;
    const rows = tailSuggestions(guesses, answers, data.hard, data.effort,
        row => self.postMessage({fallback, row}));
    self.postMessage({fallback, rows});
};
