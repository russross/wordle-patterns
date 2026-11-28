import {suggestions} from './solver.js';

// Each job owns one worker. A new board or option selection cancels the old job.
self.onmessage = ({data}) => {
    const {pool, survivors} = data;
    const short = survivors.filter(word => data.short.has(word));
    const base = data.hard ? survivors : data.words;
    const guesses = pool === 'short' ? base.filter(word => data.short.has(word)) : base;
    const fallback = pool === 'mixed' && !short.length;
    const answers = pool === 'long' || fallback ? survivors : short;
    self.postMessage({fallback, rows: suggestions(guesses, answers, data.hard)});
};
