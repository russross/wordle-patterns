import {colorMasks, loadSolver, places} from './solver.js';
import {compareHistograms, DEFAULT_EFFORT} from './tail.js';

const $ = id => document.getElementById(id);
const colors = ['gray', 'yellow', 'green'];
const history = [];
let words = [], short = new Set(), feedback, filterAnswers;
let draft = '', tiles = [], masks = [];
let worker, activeSearch, nextSearch;
let tableReady = false;
const meter = $('progress');
const hint = $('hint');
const settings = $('solver-settings');
const {pool, mode, effort} = settings.elements;
let interrupted = false;
let pendingResume;
let cancelTimeout;
const statusArea = $('search-status');
let openings;
const survivors = () => history.at(-1)?.remaining ?? words;
const solved = () => history.at(-1)?.pattern === 242;
const finished = () => solved() || history.length === 6;
const format = new Intl.NumberFormat('en-US');
const instruction = 'Type a word, tap tiles to set colors, then press Enter.';

function element(tag, text = '', className = '') {
    const node = document.createElement(tag);
    node.textContent = text;
    node.className = className;
    return node;
}

function render() {
    const board = $('board');
    board.replaceChildren();
    for (let row = 0; row < 6; row++) {
        const past = history[row];
        const current = row === history.length && !finished();
        const word = past?.word ?? (current ? draft : '');
        const values = past?.tiles ?? tiles;
        const line = element('div', '', 'board-row' + (current ? ' current' : ''));
        const left = element('span');
        if (row === history.length - 1) {
            const undo = element('button','↩️','undo');
            undo.setAttribute('aria-label','Delete last guess');
            undo.onclick = () => { history.pop(); clearDraft(); updateBoard(); };
            left.append(undo);
        }
        line.append(left);
        for (let i = 0; i < 5; i++) {
            const editable = current && i < word.length;
            const color = word[i] ? colors[values[i]] : '';
            const tile = element(editable ? 'button' : 'span', word[i]?.toUpperCase(), 'tile');
            if (color) tile.classList.add(color);
            if (current && i === draft.length) tile.classList.add('cursor');
            if (word[i]) tile.setAttribute('aria-label', word[i] + ', ' + color);
            if (editable) tile.onclick = () => {
                for (let n = 1; n <= 3; n++) {
                    const next = (tiles[i] + n) % 3;
                    if (masks[i] & (1 << next)) { tiles[i] = next; break; }
                }
                hint.textContent = instruction;
                render();
                board.querySelectorAll('.current button.tile')[i]?.focus({preventScroll:true});
            };
            line.append(tile);
        }
        // Put the column labels beside the first guess so they share its height.
        for (const [label, value] of [['Short', past?.shortCount], ['Long', past?.remaining.length]]) {
            const cell = element('span', '', 'count');
            if (row === 0) cell.append(element('span', label, 'board-label'));
            if (value !== undefined) {
                const number = element('span', format.format(value));
                number.setAttribute('aria-label', label + ' candidates: ' + format.format(value));
                cell.append(number);
            }
            line.append(cell);
        }
        board.append(line);
    }
    // Keyboard colors summarize the strongest recorded evidence for each letter.
    const known = new Map();
    for (const row of history) [...row.word].forEach((c,i) => known.set(c, Math.max(known.get(c) ?? 0,row.tiles[i])));
    for (const key of $('keyboard').querySelectorAll('button')) {
        key.classList.remove(...colors);
        if (known.has(key.dataset.key)) key.classList.add(colors[known.get(key.dataset.key)]);
        key.disabled = !words.length || finished();
    }
}

function clearDraft() { draft = ''; tiles = []; masks = []; }

function edit(key) {
    if (!words.length || finished()) return;
    if (key === 'Enter') {
        if (!words.includes(draft)) {
            hint.textContent = draft.length < 5 ? 'Enter five letters first.' : 'This word is outside the long dictionary.';
            return;
        }
        // Any long-list probe can be recorded. Its full feedback must leave an answer.
        const pattern = tiles.reduce((p, value, i) => p + places[i] * value, 0);
        const remaining = filterAnswers(draft, pattern, survivors());
        if (!remaining.length) { hint.textContent = 'These colors leave no possible answer. Check the tiles.'; return; }
        history.push({word:draft, tiles, pattern, remaining, shortCount:remaining.filter(w => short.has(w)).length});
        clearDraft();
        updateBoard();
        return;
    }
    if (key === 'Backspace') {
        draft = draft.slice(0, -1);
        tiles.pop();
    } else if (/^[a-z]$/.test(key) && draft.length < 5) {
        draft += key;
        tiles.push(0);
    } else return;
    refreshDraft();
}

function refreshDraft() {
    masks = colorMasks(draft, survivors(), feedback);
    tiles = tiles.map((value,i) => masks[i] & (1 << value) ? value : colors.findIndex((_,c) => masks[i] & (1 << c)));
    hint.textContent = instruction;
    render();
}

function showSuggestions(container, rows, fallback, done) {
    const solutionDictionary = fallback || pool.value === 'long' ? 'long' : 'short';
    const focused = container.contains(document.activeElement) && document.activeElement.dataset.word;
    container.replaceChildren();
    if (fallback) {
        container.append(element('p', 'Mixed · shortlist exhausted, scoring long list', 'fallback'));
    }
    if (!rows.length) {
        if (done) container.append(element('p', 'No short-list answers remain.', 'message'));
        return;
    }

    // Each row uses the same turn columns. Recorded turns offset the predictions.
    const table = element('table');
    table.setAttribute('aria-label', 'Ranked guesses and predicted game lengths');
    const head = table.createTHead().insertRow();
    const longest = Math.max(...rows.map(row => row.counts?.length ?? 0));
    const turns = Array.from({length:history.length + longest}, (_, i) => i + 1);
    for (const label of longest ? ['Word', '', 'Avg'] : ['Word', 'Patterns']) {
        const heading = element('th', label);
        heading.scope = 'col';
        if (!label) {
            heading.setAttribute('aria-label', 'Total turns');
            const axis = element('div', '', 'turn-axis');
            for (const turn of turns) axis.append(element('span', String(turn)));
            heading.append(axis);
        }
        head.append(heading);
    }
    const body = table.createTBody();
    const nodes = new Map();
    let averageWidth = 5;
    table.style.setProperty('--average-width', `${averageWidth}ch`);
    function makeRow({word, counts, patterns}) {
        const row = document.createElement('tr');
        nodes.set(word, row);
        const label = word.toUpperCase() + (short.has(word) ? '*' : '');
        const button = element('button', '', 'suggestion');
        button.append(element('span', label));
        if (!short.has(word)) button.append('\u00a0');
        button.dataset.word = word;
        button.setAttribute('aria-label', 'Use ' + word.toUpperCase() + ' as next guess');
        button.onclick = () => {
            draft = word;
            tiles = new Array(word.length).fill(0);
            refreshDraft();
            $('board').focus({preventScroll:true});
        };
        row.insertCell().append(button);
        if (!counts) {
            const cell = row.insertCell();
            cell.colSpan = longest ? 2 : 1;
            cell.textContent = patterns + ' patterns';
            return row;
        }
        const total = counts.reduce((sum, n) => sum + n, 0);
        const frequencies = turns.map(turn => counts[turn - history.length - 1] ?? 0);
        const mean = (frequencies.reduce((sum, n, i) => sum + n * turns[i], 0) / total).toFixed(3);

        // Keep empty turns on the shared axis and place small counts above their bars.
        const graph = element('button', '', 'turn-graph');
        graph.setAttribute('aria-label', 'Game lengths for ' + word.toUpperCase());
        graph.setAttribute('aria-haspopup', 'dialog');
        graph.disabled = !done;
        const peak = Math.max(...counts);
        frequencies.forEach((count, i) => {
            const slot = element('span', '', 'turn-slot');
            const bar = element('span', '', turns[i] > 6 ? 'bar danger' : 'bar');
            slot.style.setProperty('--height', (100 * count / peak) + '%');
            if (turns[i] >= 7) bar.style.backgroundColor = `hsl(${(24 - (turns[i] - 7) * 7) % 360} 75% 65%)`;
            if (count) slot.append(bar);
            if (count / total < .2) slot.prepend(element('small', format.format(count)));
            graph.append(slot);
        });

        // Use the same counts for the detail view even if the ranking updates.
        graph.onclick = () => {
            const dialog = $('distribution');
            const list = element('ol');
            const lastTurn = frequencies.findLastIndex(count => count > 0);
            for (const count of frequencies.slice(0, lastTurn + 1)) {
                list.append(element('li', format.format(count)));
            }
            dialog.replaceChildren(element('h2', word.toUpperCase()),
                element('p', `(from the ${short.has(word) ? 'short' : 'long'} dictionary)`),
                element('p', `Expected total turns required for each of the ${format.format(total)} remaining ${total === 1 ? 'solution' : 'solutions'} from the ${solutionDictionary} dictionary:`),
                list, element('p', 'Average of ' + mean + ' turns.'));
            dialog.showModal();
        };
        row.insertCell().append(graph);
        // Widen every average together when a rounded value adds an integer digit.
        if (mean.length > averageWidth) {
            averageWidth = mean.length;
            table.style.setProperty('--average-width', `${averageWidth}ch`);
        }
        const average = row.insertCell();
        average.className = 'average';
        average.append(element('span', mean));
        return row;
    }
    for (const item of rows) body.append(makeRow(item));
    container.append(table);
    if (focused) container.querySelector(`[data-word="${focused}"]`)?.focus({preventScroll:true});

    // Move a scored row in place when the current turn axis still fits.
    return (item, nextWord) => {
        if (item.counts.length > longest || !nodes.has(item.word)) return false;
        const old = nodes.get(item.word);
        const restoreFocus = old.contains(document.activeElement);
        old.remove();
        const row = makeRow(item);
        body.insertBefore(row, nodes.get(nextWord) ?? null);
        if (restoreFocus) row.querySelector('.suggestion').focus({preventScroll:true});
        return true;
    };
}

// Keep the lookup table across searches. Only the latest board waits for the worker.
function dispatchSearch() {
    if (!tableReady || activeSearch || !nextSearch) return;
    activeSearch = nextSearch;
    nextSearch = undefined;
    activeSearch.start();
    worker.postMessage(activeSearch.input);
}

function statusButton(text, action) {
    const button = element('button', text);
    button.onclick = action;
    return button;
}

function showStatus(message, button) {
    hideMeter();
    const label = element('p', message, 'message');
    label.setAttribute('role', 'status');
    statusArea.replaceChildren(label);
    if (button) statusArea.append(button);
}

function hideMeter() {
    meter.hidden = true;
    hint.hidden = false;
}

function showMeter(max, value, button) {
    hint.hidden = true;
    meter.hidden = false;
    meter.max = max;
    meter.value = value;
    statusArea.replaceChildren();
    if (button) statusArea.append(button);
}

// Reconcile the footer and queued board whenever a worker becomes idle.
function clearCancelTimeout() {
    clearTimeout(cancelTimeout);
    cancelTimeout = undefined;
}

function settle() {
    clearCancelTimeout();
    hideMeter();
    statusArea.replaceChildren();
    if (nextSearch) dispatchSearch();
    else if (interrupted) {
        for (const graph of $('reports').querySelectorAll('.turn-graph')) graph.disabled = false;
        showStatus('Search stopped', statusButton('Restart search', refresh));
    }
}

function workerFailed() {
    clearCancelTimeout();
    worker?.terminate();
    worker = activeSearch = nextSearch = pendingResume = undefined;
    tableReady = false;
    showStatus('Could not load or run the suggestion worker.', statusButton('Retry', refresh));
}

function startWorker() {
    tableReady = false;
    showMeter(words.length || 1, 0);
    let job;
    try {
        job = new Worker('./worker.js', {type:'module'});
    } catch {
        workerFailed();
        return;
    }
    worker = job;
    job.onmessage = ({data}) => {
        if (worker !== job) return;
        if (data.completed !== undefined) {
            meter.max = data.total;
            meter.value = data.completed;
        } else if (data.ready) {
            tableReady = true;
            settle();
        } else if (data.failed) {
            workerFailed();
        } else if (data.percent !== undefined) {
            if (!activeSearch.receive) {
                job.postMessage({cancel:true});
                return;
            }
            if (data.candidates) activeSearch.receive(data);
            meter.value = data.percent;
            resumeAfterPaint();
        } else {
            activeSearch.receive?.(data);
            if (!data.row) {
                activeSearch = undefined;
                settle();
            }
        }
    };
    job.onerror = job.onmessageerror = () => {
        if (worker === job) workerFailed();
    };
}

// A visible page paints the meter before the posted task resumes the worker.
// Hidden pages can continue immediately because animation frames may be suspended.
const painted = new MessageChannel();
let frameTicket = 0;
function continueWorker() {
    if (pendingResume === undefined) return;
    pendingResume = undefined;
    worker.postMessage(activeSearch.receive ? {resume:true} : {cancel:true});
}
painted.port1.onmessage = ({data}) => {
    if (pendingResume === data) continueWorker();
};
document.addEventListener('visibilitychange', () => {
    if (document.hidden) continueWorker();
});
function resumeAfterPaint() {
    const ticket = ++frameTicket;
    pendingResume = ticket;
    if (document.hidden) continueWorker();
    else requestAnimationFrame(() => painted.port2.postMessage(ticket));
}

function cancelSearch(explicit) {
    interrupted = explicit;
    activeSearch.receive = undefined;
    const search = activeSearch;
    function forceStop() {
        if (activeSearch !== search) return;
        clearCancelTimeout();
        worker.terminate();
        activeSearch = pendingResume = undefined;
        startWorker();
    }

    // Keep the original deadline when further edits replace the queued board.
    if (explicit) clearCancelTimeout();
    else cancelTimeout ??= setTimeout(forceStop, 3000);
    showStatus(explicit ? 'Canceling search…' : 'Canceling previous search…');
    continueWorker();
}

// Check the selected list before passing cached rows to the table renderer.
function isOpeningList(rows) {
    return Array.isArray(rows) && rows.length > 0 && rows.every(row =>
        typeof row?.word === 'string' && /^[a-z]{5}$/.test(row.word) &&
        Array.isArray(row.counts) && row.counts.every(count => Number.isSafeInteger(count) && count >= 0) &&
        row.counts.some(count => count > 0));
}

function refresh() {
    // Replace the pending board even when the new board needs no worker search.
    nextSearch = undefined;
    interrupted = false;
    if (activeSearch) cancelSearch(false);
    else if (!worker) startWorker();
    else if (tableReady) statusArea.replaceChildren();

    const reports = $('reports');
    reports.replaceChildren();
    $('scroll').scrollTop = 0;
    if (!words.length) return;
    if (finished()) {
        reports.append(element('p', solved() ? 'Solved in ' + history.length + ' guesses.' : 'Six guesses entered.', 'message'));
        return;
    }
    const input = readSettings();
    const opening = !history.length && openings?.[input.pool]?.[input.mode]?.[input.effort];
    const list = element('div');
    reports.append(list);
    if (isOpeningList(opening)) {
        showSuggestions(list, opening, false, true);
        return;
    }

    const pending = new Map();
    let updateRow;
    if (!worker) return;
    const clues = history.map(({word, pattern}) => ({word, pattern}));
    const search = {
        input:{clues,...input},
        start() {
            showMeter(100, 0, statusButton('Stop search', () => cancelSearch(true)));
        },
        receive
    };
    function compareWords(a, b) {
        return Number(short.has(b)) - Number(short.has(a)) || a.localeCompare(b);
    }
    function receive(data) {
        if (data.candidates || data.row) {
            if (data.candidates) {
                for (const r of data.candidates) pending.set(r.word, r);
            } else {
                pending.set(data.row.word, {...pending.get(data.row.word), ...data.row});
            }
            const rows = [...pending.values()].sort((a, b) => {
                if (a.counts && b.counts) return compareHistograms(a.counts,b.counts) || compareWords(a.word, b.word);
                if (a.counts || b.counts) return a.counts ? -1 : 1;
                return 0; // Preserve the solver’s heuristic order for pending guesses.
            });
            if (data.row) {
                const i = rows.findIndex(r => r.word === data.row.word);
                if (updateRow?.(rows[i], rows[i + 1]?.word)) return;
            }
            updateRow = showSuggestions(list, rows, data.fallback, false);
            return;
        }
        showSuggestions(list, data.rows, data.fallback, true);
    }
    nextSearch = search;
    dispatchSearch();
}

function updateBoard() {
    render();
    hint.textContent = finished() ? 'Undo the last row to revise the board.' : instruction;
    refresh();
}

for (const row of ['qwertyuiop','asdfghjkl','zxcvbnm']) {
    const line = element('div','','keyrow');
    const keys = [...row];
    if (keys[0] === 'z') {
        keys.unshift('Enter');
        keys.push('Backspace');
    }
    for (const key of keys) {
        const label = key === 'Backspace' ? '⌫' : key === 'Enter' ? 'Enter' : key.toUpperCase();
        const button = element('button',label,'key');
        button.dataset.key = key;
        button.setAttribute('aria-label',key);
        if (key.length > 1) button.classList.add('wide');
        if (key === 'Enter') button.classList.add('enter');
        button.onclick = () => edit(key);
        line.append(button);
    }
    $('keyboard').append(line);
}
$('distribution').onclick = () => $('distribution').close();
$('help-button').onclick = () => $('help').showModal();
$('settings-button').onclick = () => $('settings').showModal();
document.addEventListener('keydown', event => {
    if (document.querySelector('dialog[open]')) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.target.matches('select,input')) return;
    if (event.key === 'Enter' && event.target.matches('button') && !event.target.closest('#keyboard')) return;
    if (/^[a-z]$/i.test(event.key) || ['Backspace','Enter'].includes(event.key)) {
        event.preventDefault();
        edit(event.key.length === 1 ? event.key.toLowerCase() : event.key);
    }
});
function readSettings() {
    return {pool:pool.value, mode:mode.value, effort:effort.valueAsNumber};
}

effort.value = String(DEFAULT_EFFORT);
// Restore each valid setting independently using the existing storage format.
try {
    const saved = JSON.parse(localStorage.getItem('settings') ?? 'null');
    if (saved && typeof saved === 'object') {
        if (['mixed', 'short', 'long'].includes(saved.pool)) pool.value = saved.pool;
        if (['normal', 'hard', 'strict'].includes(saved.mode)) mode.value = saved.mode;
        else if (typeof saved.hard === 'boolean') mode.value = saved.hard ? 'hard' : 'normal';
        if (Number.isInteger(saved.effort) && saved.effort >= Number(effort.min) && saved.effort <= Number(effort.max)) {
            effort.value = String(saved.effort);
        }
    }
} catch { /* Continue with the defaults when storage cannot be read. */ }

const updateEffort = () => { $('effort-value').value = effort.value; };
updateEffort();
effort.oninput = updateEffort;
settings.onchange = () => {
    try {
        localStorage.setItem('settings', JSON.stringify(readSettings()));
    } catch { /* The current session can still use these settings. */ }
    if (words.length) refresh();
};
$('reset').onclick = () => { history.length = 0; clearDraft(); updateBoard(); };
startWorker();
const [solver, cache] = await Promise.all([loadSolver(),
    fetch('openings.json', {signal:AbortSignal.timeout(5000)})
        .then(r => r.ok ? r.json() : null).catch(() => null)]);
({words, short, feedback, filterAnswers} = solver);
openings = cache?.modes;
updateBoard();
