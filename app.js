import {colorMasks, loadSolver, places} from './solver.js';
import {compareHistograms} from './tail.js';

const $ = id => document.getElementById(id);
const colors = ['gray', 'yellow', 'green'];
const history = [];
let words = [], isShort, feedback, filterAnswers;
let draft = '', tiles = [], masks = [];
let worker, activeSearch, nextSearch;
let report, preview;
let tableReady = false;
let tableSnapshot;
const meter = $('progress');
const hint = $('hint');
const settings = $('solver-settings');
const {pool, mode, metric, thinkingTime, suggestions} = settings.elements;
let interrupted = false;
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
        history.push({word:draft, tiles, pattern, remaining, shortCount:remaining.filter(isShort).length});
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
    syncPreview();
}

function showSuggestions(container, rows, fallback, done) {
    const solutionDictionary = fallback || pool.value === 'long' ? 'long' : 'short';
    const focused = container.contains(document.activeElement) && document.activeElement.dataset.word;
    container.replaceChildren();
    if (fallback) {
        container.append(element('p', 'Mixed · shortlist exhausted, scoring long list', 'fallback'));
    }
    if (!rows.length) {
        if (done && !interrupted) container.append(element('p', 'No short-list answers remain.', 'message'));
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
        row.classList.toggle('proposed', word === draft);
        const label = word.toUpperCase() + (isShort(word) ? '*' : '');
        const button = element('button', '', 'suggestion');
        button.append(element('span', label));
        if (!isShort(word)) button.append('\u00a0');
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
                element('p', `(from the ${isShort(word) ? 'short' : 'long'} dictionary)`),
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

function highlightDraft(center) {
    const scroll = $('scroll');
    const old = scroll.querySelector('.proposed');
    const row = draft.length === 5 && scroll.querySelector(`[data-word="${draft}"]`)?.closest('tr');
    if (old !== row) old?.classList.remove('proposed');
    if (!row) return;
    row.classList.add('proposed');
    if (center && scroll.scrollHeight > scroll.clientHeight) {
        const bounds = row.getBoundingClientRect();
        const heading = row.closest('table').tHead.offsetHeight;
        const middle = scroll.getBoundingClientRect().top + (heading + scroll.clientHeight) / 2;
        scroll.scrollTop += bounds.top + bounds.height / 2 - middle;
    }
}

function renderReport(changedWord) {
    const rows = [...report.rows.values()];
    if (preview) rows.push(preview.row);
    rows.sort(compareRows);
    const index = rows.findIndex(row => row.word === changedWord);
    if (index >= 0 && report.updateRow?.(rows[index], rows[index + 1]?.word)) {
        if (changedWord === draft) highlightDraft(true);
        return;
    }
    report.updateRow = showSuggestions(report.list, rows, report.fallback, report.done);
    highlightDraft(true);
}

function syncPreview() {
    if (!report) return;
    if (preview?.row.word === draft) return;
    // Clearing a temporary row also invalidates its job, even if it is still queued.
    const previous = preview;
    preview = undefined;
    if (draft.length === 5 && words.includes(draft) && !report.rows.has(draft)) {
        const remaining = survivors();
        const short = remaining.filter(isShort);
        report.fallback = report.input.pool === 'mixed' && !short.length;
        const targets = report.input.pool === 'long' || report.fallback ? remaining : short;
        const patterns = new Set(targets.map(answer => feedback(draft, answer))).size;
        preview = {row:{word:draft, patterns}};
        if (patterns) preview.search = previewSearch(preview);
    }
    if (preview || previous) {
        if (previous) $('scroll').scrollTop = 0;
        renderReport();
    } else highlightDraft(true);

    if (previous && activeSearch && activeSearch === previous.search) cancelSearch();
    else if (!activeSearch && tableReady) settle();
}

function previewSearch(proposal) {
    const word = proposal.row.word;
    const board = report;
    return {
        // A draft can be created while the worker is still selecting the board effort.
        get input() { return {...board.input, proposed:word, effort:board.effort}; },
        start() {
            showMeter(100, 0, statusButton('Stop search', () => {
                proposal.stopped = true;
                cancelSearch();
            }), `Evaluation progress for ${word.toUpperCase()}`);
        },
        receive({rows, effort}) {
            if (effort !== undefined && !board.cachedOpening) board.effort = effort;
            if (!rows) return;
            proposal.row = {...proposal.row, ...rows[0]};
            renderReport(word);
        }
    };
}

// Keep the lookup table across jobs. A board search has priority over its draft.
function dispatchSearch() {
    if (!tableReady || activeSearch) return;
    const evaluation = preview && !preview.stopped && !preview.row.counts && preview.search;
    activeSearch = nextSearch || evaluation || undefined;
    if (!activeSearch) return;
    nextSearch = undefined;
    activeSearch.start();
    highlightDraft(true);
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

function showMeter(max, value, button, label = 'Solver progress') {
    hint.hidden = true;
    meter.hidden = false;
    meter.max = max;
    meter.value = value;
    meter.setAttribute('aria-label', label);
    statusArea.replaceChildren();
    if (button) statusArea.append(button);
}

// Reconcile the footer and queued board whenever a worker becomes idle.
function settle() {
    hideMeter();
    statusArea.replaceChildren();
    dispatchSearch();
    if (activeSearch) return;
    if (preview?.stopped) {
        showStatus('Evaluation stopped', statusButton('Restart evaluation', () => {
            preview.stopped = false;
            settle();
        }));
    } else if (interrupted) {
        showStatus('Search stopped', statusButton('Restart search', refresh));
    }
    highlightDraft(true);
}

function workerFailed() {
    worker?.terminate();
    worker = activeSearch = nextSearch = undefined;
    tableReady = false;
    showStatus('Could not load or run the suggestion worker.', statusButton('Retry', refresh));
}

function startWorker() {
    tableReady = false;
    if (!tableSnapshot) showMeter(words.length || 1, 0);
    else {
        hideMeter();
        statusArea.replaceChildren();
    }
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
            if (data.snapshot) tableSnapshot = data.snapshot;
            tableReady = true;
            settle();
        } else if (data.failed) {
            workerFailed();
        } else if (data.percent !== undefined) {
            if (data.candidates) activeSearch.receive(data);
            meter.value = data.percent;
            // The page can paint after this handler returns while the worker continues.
            job.postMessage({resume:true});
        } else {
            activeSearch.receive(data);
            if (!data.row) {
                activeSearch = undefined;
                settle();
            }
        }
    };
    job.onerror = job.onmessageerror = () => {
        if (worker === job) workerFailed();
    };
    // Structured cloning gives the replacement its own copy while the page keeps the snapshot.
    try {
        job.postMessage({snapshot:tableSnapshot});
    } catch {
        workerFailed();
    }
}

function cancelSearch() {
    worker.terminate();
    activeSearch = undefined;
    startWorker();
}

function compareWords(a, b) {
    return Number(isShort(b)) - Number(isShort(a)) || a.localeCompare(b);
}

function compareScoredRows(a, b) {
    return compareHistograms(a.counts, b.counts, report.input.metric, history.length) || compareWords(a.word, b.word);
}

function compareRows(a, b) {
    if (a.counts && b.counts) return compareScoredRows(a, b);
    return Number(Boolean(b.counts)) - Number(Boolean(a.counts));
}

// The cache stores heuristic order so its prefix matches the live candidates.
function isOpeningList(rows, count) {
    return Array.isArray(rows) && rows.length >= count && rows.every(row =>
        typeof row?.word === 'string' && /^[a-z]{5}$/.test(row.word) &&
        Array.isArray(row.counts) && row.counts.every(count => Number.isSafeInteger(count) && count >= 0) &&
        row.counts.some(count => count > 0));
}

function refresh() {
    // Replace the pending board even when the new board needs no worker search.
    nextSearch = undefined;
    report = preview = undefined;
    interrupted = false;
    if (activeSearch) cancelSearch();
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
    const list = element('div');
    reports.append(list);
    const clues = history.map(({word, pattern}) => ({word, pattern}));
    const input = {clues,...readSettings()};
    report = {list, input, rows:new Map(), fallback:false, done:false};
    const opening = !history.length && openings?.find(entry =>
        entry?.dictionary === input.pool && entry.mode === input.mode && entry.metric === input.metric
    )?.suggestions;
    if (isOpeningList(opening, input.suggestions)) {
        report.cachedOpening = true;
        for (const row of opening.slice(0, input.suggestions)) report.rows.set(row.word, row);
        report.done = true;
        renderReport();
        syncPreview();
        return;
    }

    nextSearch = {
        input,
        start() {
            showMeter(100, 0, statusButton('Stop search', () => {
                interrupted = true;
                report.done = true;
                renderReport();
                cancelSearch();
            }));
        },
        receive
    };
    // Candidate batches can include the draft before its queued job starts.
    function receive(data) {
        if (data.effort !== undefined) report.effort = data.effort;
        report.fallback = data.fallback;
        if (data.row) {
            const {word} = data.row;
            report.rows.set(word, {...report.rows.get(word), ...data.row});
        } else {
            for (const row of data.rows ?? data.candidates) report.rows.set(row.word, row);
            report.done = Boolean(data.rows);
            if (preview && report.rows.has(preview.row.word)) preview = undefined;
        }
        renderReport(data.row?.word);
    }
    dispatchSearch();
    syncPreview();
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
    return {pool:pool.value, mode:mode.value, metric:metric.value, suggestions:suggestions.valueAsNumber,
            thinkingTime:thinkingTime.valueAsNumber};
}

thinkingTime.value = thinkingTime.defaultValue;
metric.value = 'shortwins';
// Restore each valid setting independently using the existing storage format.
try {
    const saved = JSON.parse(localStorage.getItem('settings') ?? 'null');
    if (saved && typeof saved === 'object') {
        if (['mixed', 'short', 'long'].includes(saved.pool)) pool.value = saved.pool;
        if (['normal', 'hard', 'strict'].includes(saved.mode)) mode.value = saved.mode;
        else if (typeof saved.hard === 'boolean') mode.value = saved.hard ? 'hard' : 'normal';
        const count = saved.suggestions;
        if (Number.isInteger(count) && count >= Number(suggestions.min) && count <= Number(suggestions.max)) {
            suggestions.valueAsNumber = count;
        }
    }
} catch { /* Continue with the defaults when storage cannot be read. */ }

for (const slider of [thinkingTime, suggestions]) {
    const output = $(slider.id + '-value');
    const update = () => { output.value = slider.value; };
    update();
    slider.oninput = update;
}
settings.onchange = () => {
    try {
        const {pool, mode, suggestions} = readSettings();
        localStorage.setItem('settings', JSON.stringify({pool, mode, suggestions}));
    } catch { /* The current session can still use these settings. */ }
    if (words.length) refresh();
};
$('reset').onclick = () => { history.length = 0; clearDraft(); updateBoard(); };
startWorker();
const [solver, cache] = await Promise.all([loadSolver(),
    fetch('openings.json', {signal:AbortSignal.timeout(5000)})
        .then(r => r.ok ? r.json() : null).catch(() => null)]);
({words, isShort, feedback, filterAnswers} = solver);
openings = Array.isArray(cache) ? cache : null;
updateBoard();
