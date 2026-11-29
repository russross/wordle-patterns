import {colorMasks, dictionarySignature, loadSolver, places} from './solver.js';
import {compareHistograms, DEFAULT_EFFORT} from './tail.js';

const $ = id => document.getElementById(id);
const colors = ['gray', 'yellow', 'green'];
const history = [];
let words = [], short = new Set(), feedback, filterAnswers;
let draft = '', tiles = [], masks = [];
let worker, activeSearch, nextSearch;
let tableReady = false;
let buildProgressBar;
let completedTableRows = 0;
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
                $('hint').textContent = instruction;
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
            $('hint').textContent = draft.length < 5 ? 'Enter five letters first.' : 'This word is outside the long dictionary.';
            return;
        }
        // Any long-list probe can be recorded. Its full feedback must leave an answer.
        const pattern = tiles.reduce((p, value, i) => p + places[i] * value, 0);
        const remaining = filterAnswers(draft, pattern, survivors());
        if (!remaining.length) { $('hint').textContent = 'These colors leave no possible answer. Check the tiles.'; return; }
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
    $('hint').textContent = instruction;
    render();
}

function showSuggestions(container, rows, fallback, done) {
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
    const longest = Math.max(...rows.map(row => row.counts.length));
    for (const label of ['Word', 'Mean', ...Array.from({length:longest}, (_, i) => history.length + i + 1)]) {
        const heading = element('th', String(label));
        heading.scope = 'col';
        if (label === 'Mean') {
            heading.title = 'Mean turns';
            heading.setAttribute('aria-label', 'Mean turns');
        }
        head.append(heading);
    }
    const body = table.createTBody();
    for (const {word, counts} of rows) {
        const row = body.insertRow();
        const label = word.toUpperCase() + (short.has(word) ? '*' : '');
        const button = element('button', label, 'suggestion');
        button.dataset.word = word;
        button.setAttribute('aria-label', 'Use ' + word.toUpperCase() + ' as next guess');
        button.onclick = () => {
            draft = word;
            tiles = new Array(word.length).fill(0);
            refreshDraft();
            $('board').focus({preventScroll:true});
        };
        const mean = history.length + counts.reduce((sum, n, i) => sum + n * (i + 1), 0) /
            counts.reduce((sum, n) => sum + n, 0);
        row.insertCell().append(button);
        row.insertCell().textContent = mean.toFixed(3);
        for (let i = 0; i < longest; i++) row.insertCell().textContent = format.format(counts[i] ?? 0);
    }
    container.append(table);
    if (focused) container.querySelector(`[data-word="${focused}"]`)?.focus({preventScroll:true});
}

// Keep the precomputed table in one worker. Superseded searches finish in
// the background while only the latest board waits to be submitted.
function dispatchSearch() {
    if (!tableReady || activeSearch || !nextSearch) return;
    activeSearch = nextSearch;
    nextSearch = undefined;
    activeSearch.start();
    worker.postMessage(activeSearch.input);
}

function startWorker() {
    tableReady = false;
    completedTableRows = 0;
    const job = new Worker('./worker.js', {type:'module'});
    job.onmessage = ({data}) => {
        if (data.completed !== undefined) {
            completedTableRows = data.completed;
            if (buildProgressBar) buildProgressBar.value = completedTableRows;
            return;
        }
        if (data.ready) {
            tableReady = true;
            buildProgressBar?.remove();
            dispatchSearch();
            return;
        }
        const search = activeSearch;
        if (data.startup) {
            buildProgressBar?.remove();
            const latest = nextSearch ?? search;
            activeSearch = nextSearch = worker = undefined;
            job.terminate();
            latest?.receive?.(data);
            return;
        }
        search?.receive?.(data);
        if (!data.row) {
            activeSearch = undefined;
            dispatchSearch();
        }
    };
    job.onerror = job.onmessageerror = () => {
        buildProgressBar?.remove();
        const search = nextSearch ?? activeSearch;
        activeSearch = nextSearch = worker = undefined;
        job.terminate();
        search?.receive?.({failed:true});
    };
    return job;
}

function tableProgress() {
    const bar = element('progress', '', 'table-progress');
    bar.setAttribute('aria-label', 'Building feedback lookup table');
    bar.max = words.length;
    bar.value = completedTableRows;
    buildProgressBar = bar;
    return bar;
}

function refresh() {
    if (activeSearch) activeSearch.receive = undefined;
    nextSearch = undefined;
    const reports = $('reports');
    buildProgressBar = undefined;
    reports.replaceChildren();
    $('scroll').scrollTop = 0;
    if (!words.length) return;
    if (finished()) {
        reports.append(element('p', solved() ? 'Solved in ' + history.length + ' guesses.' : 'Six guesses entered.', 'message'));
        return;
    }
    const pool = $('pool').value;
    const hard = $('hard').checked;
    const effort = Number($('effort').value);
    const opening = !history.length && openings?.[pool]?.[hard ? 'hard' : 'normal']?.[effort];
    const list = element('div');
    reports.append(list);
    if (Array.isArray(opening) && opening.length === 20) {
        if (worker && !tableReady) {
            list.before(tableProgress());
        }
        showSuggestions(list, opening, false, true);
        return;
    }

    // Older cache entries contain just the winner. Show it while loading alternatives.
    const preview = Array.isArray(opening) ? opening : opening ? [opening] : [];
    const pending = new Map(preview.map(row => [row.word, row]));
    showSuggestions(list, [...pending.values()], false, false);
    const loading = element('p', '', 'message');
    loading.setAttribute('role', 'status');
    const label = element('span');
    const cancel = element('button', 'Cancel');
    if (preview.length && worker && !tableReady) list.before(loading);
    else reports.append(loading);

    const showRetry = (text, role) => {
        const retry = element('button', 'Retry');
        retry.onclick = refresh;
        loading.setAttribute('role', role);
        loading.replaceChildren(text, ' ', retry);
    };
    const failed = () => showRetry('Could not load or run the suggestion worker.', 'alert');
    try {
        worker ??= startWorker();
    } catch {
        failed();
        return;
    }
    const clues = history.map(({word, pattern}) => ({word, pattern}));
    if (tableReady) {
        label.textContent = 'Waiting for previous search…';
        loading.append(label, ' ', cancel);
    } else {
        loading.append(tableProgress());
    }
    const search = {
        input:{clues,pool,hard,effort},
        start() {
            reports.append(loading);
            loading.replaceChildren(label, ' ', cancel);
            label.textContent = opening ? 'Calculating more suggestions…' : 'Calculating suggestions…';
        },
        receive
    };
    cancel.onclick = () => {
        if (nextSearch === search) nextSearch = undefined;
        search.receive = undefined;
        showRetry('Calculation canceled.', 'status');
    };
    function receive(data) {
        if (data.failed) { failed(); return; }
        if (data.row) {
            pending.set(data.row.word, data.row);
            const rows = [...pending.values()].sort((a, b) =>
                compareHistograms(a.counts, b.counts) || (a.word < b.word ? -1 : 1));
            showSuggestions(list, rows, data.fallback, false);
            label.textContent = 'Calculating more suggestions…';
            return;
        }
        showSuggestions(list, data.rows, data.fallback, true);
        loading.remove();
    }
    nextSearch = search;
    dispatchSearch();
}

function updateBoard() {
    render();
    $('hint').textContent = finished() ? 'Undo the last row to revise the board.' : instruction;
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
$('help-button').onclick = () => $('help').showModal();
document.addEventListener('keydown', event => {
    if ($('help').open) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.target.matches('select,input')) return;
    if (event.key === 'Enter' && event.target.matches('button') && !event.target.closest('#keyboard')) return;
    if (/^[a-z]$/i.test(event.key) || ['Backspace','Enter'].includes(event.key)) {
        event.preventDefault();
        edit(event.key.length === 1 ? event.key.toLowerCase() : event.key);
    }
});
for (let effort = 1; effort <= 32; effort++) {
    $('effort').append(new Option(String(effort), String(effort), effort === DEFAULT_EFFORT));
}
$('effort').value = String(DEFAULT_EFFORT);
$('pool').onchange = $('hard').onchange = $('effort').onchange = () => refresh();
$('reset').onclick = () => { history.length = 0; clearDraft(); updateBoard(); };
worker = startWorker();
const [solver, cache] = await Promise.all([loadSolver(),
    fetch('opening.json', {signal:AbortSignal.timeout(5000)})
        .then(r => r.ok ? r.json() : null).catch(() => null)]);
({words, short, feedback, filterAnswers} = solver);
if (cache?.algorithm === 'tail-v1' && cache.signature === dictionarySignature(words, [...short])) openings = cache.modes;
updateBoard();
