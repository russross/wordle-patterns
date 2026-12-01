import {loadSolver} from './solver.js';

// The first message supplies the table when this worker replaces an older one.
self.onmessage = async ({data:{snapshot}}) => {
    let rows, candidates, solver;
    try {
        solver = await loadSolver((row, preview, fallback) => {
            if (preview) self.postMessage({fallback, row});
            else rows.push(row);
        }, completed => self.postMessage({completed, total:solver.words.length}), candidate => candidates.push(candidate));
        const built = solver.prepare(snapshot);
        snapshot = undefined;

        // Only accept searches once the table has been built or restored.
        let fallback;
        self.onmessage = ({data}) => {
            try {
                candidates = [];
                if (!data.resume) {
                    rows = [];
                    const plan = solver.suggest(data);
                    fallback = plan.fallback;
                    self.postMessage({...plan, candidates, percent:0});
                    return;
                }
                const percent = solver.advance();
                if (percent >= 0) self.postMessage(candidates.length ? {fallback, candidates, percent} : {percent});
                else self.postMessage({fallback, rows});
            } catch {
                self.postMessage({failed:true});
            }
        };
        if (built) self.postMessage({ready:true, snapshot:built}, [built]);
        else self.postMessage({ready:true});
    } catch {
        self.postMessage({failed:true});
    }
};
