import {loadSolver} from './solver.js';

let rows;
loadSolver((row, preview, fallback) => {
    if (preview) self.postMessage({fallback, row});
    else rows.push(row);
}, completed => self.postMessage({completed})).then(solver => {
    solver.prepare();
    // The page submits searches only after the lookup table is ready.
    self.onmessage = ({data}) => {
        try {
            rows = [];
            const fallback = solver.suggest(data);
            self.postMessage({fallback, rows});
        } catch {
            self.postMessage({failed:true});
        }
    };
    self.postMessage({ready:true});
}).catch(() => self.postMessage({failed:true, startup:true}));
