import {loadSolver} from './solver.js';

let rows, tableRows;
let candidates = [];
loadSolver((row, preview, fallback) => {
    if (preview) self.postMessage({fallback, row});
    else rows.push(row);
}, completed => self.postMessage({completed, total:tableRows}), candidate => candidates.push(candidate)).then(solver => {
    tableRows = solver.words.length;
    solver.prepare();
    // The page submits searches only after the lookup table is ready.
    let fallback;
    self.onmessage = ({data}) => {
        try {
            if (data.cancel) {
                solver.cancel();
                rows = [];
                self.postMessage({canceled:true});
                return;
            }
            candidates = [];
            if (!data.resume) {
                rows = [];
                fallback = solver.suggest(data);
                self.postMessage({fallback, candidates, percent:0});
                return;
            }
            const percent = solver.advance();
            if (percent >= 0) self.postMessage(candidates.length ? {fallback, candidates, percent} : {percent});
            else self.postMessage({fallback, rows});
        } catch {
            solver.cancel();
            self.postMessage({failed:true});
        }
    };
    self.postMessage({ready:true});
}).catch(() => self.postMessage({failed:true, startup:true}));
