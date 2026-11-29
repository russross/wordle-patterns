import {colorMasks, dictionarySignature, feedback, places} from './solver.js';
import {DEFAULT_EFFORT} from './tail.js';

const $ = id => document.getElementById(id);
const colors = ['gray', 'yellow', 'green'];
const history = [];
let words = [], short = new Set();
let draft = '', tiles = [], masks = [];
let worker;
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
    const labels = element('div', '', 'board-row board-label');
    const spacer = element('span');
    spacer.style.gridColumn = 'span 6';
    labels.append(spacer, element('span','Short'), element('span','Long'));
    board.append(labels);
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
        line.append(element('span',past ? format.format(past.shortCount) : '', 'count'),
            element('span',past ? format.format(past.remaining.length) : '', 'count'));
        board.append(line);
    }
    $('status').textContent = solved() ? 'Solved' : finished() ? 'Finished' : 'Turn ' + (history.length + 1);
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
        const remaining = survivors().filter(w => feedback(draft, w) === pattern);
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
    masks = colorMasks(draft, survivors());
    tiles = tiles.map((value,i) => masks[i] & (1 << value) ? value : colors.findIndex((_,c) => masks[i] & (1 << c)));
    $('hint').textContent = instruction;
    render();
}

function showSuggestion({fallback, result}) {
    const reports = $('reports');
    if (fallback) {
        reports.append(element('p', 'Mixed · shortlist exhausted, scoring long list', 'fallback'));
    }
    if (!result) {
        reports.append(element('p', 'No short-list answers remain.', 'message'));
        return;
    }

    const {word, counts} = result;
    const label = (short.has(word) ? '*' : '') + word.toUpperCase();
    const button = element('button', label, 'suggestion');
    button.setAttribute('aria-label', 'Use ' + word.toUpperCase() + ' as next guess');
    button.onclick = () => {
        draft = word;
        tiles = new Array(word.length).fill(0);
        refreshDraft();
        $('board').focus({preventScroll:true});
    };

    const mean = history.length + counts.reduce((sum, n, i) => sum + n * (i + 1), 0) /
        counts.reduce((sum, n) => sum + n, 0);
    const summary = element('div', '', 'suggestion-summary');
    summary.append(button, element('span', mean.toFixed(3) + ' mean total turns'));
    reports.append(summary);

    // The planner counts from the next guess. The displayed histogram includes recorded turns.
    const table = element('table');
    table.setAttribute('aria-label', 'Predicted game lengths');
    const turns = table.createTHead().insertRow();
    const totals = table.createTBody().insertRow();
    const rowLabel = element('th', 'Answers');
    rowLabel.scope = 'row';
    turns.append(element('th', 'Turns'));
    totals.append(rowLabel);
    for (const [i, count] of counts.entries()) {
        const heading = element('th', String(history.length + i + 1));
        heading.scope = 'col';
        turns.append(heading);
        totals.insertCell().textContent = format.format(count);
    }
    reports.append(table);
}

function refresh() {
    worker?.terminate();
    worker = undefined;
    const reports = $('reports');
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
    const opening = openings?.[pool]?.[hard ? 'hard' : 'normal']?.[effort];
    if (!history.length && opening) {
        showSuggestion({result:opening});
        return;
    }
    const loading = element('p','Calculating suggestions…','message');
    reports.append(loading);
    const job = new Worker('./worker.js', {type:'module'});
    worker = job;
    job.onmessage = ({data}) => {
        if (worker !== job) return;
        showSuggestion(data);
        loading.remove();
        job.terminate();
        worker = undefined;
    };
    job.onerror = () => {
        if (worker !== job) return;
        loading.textContent = 'Calculation interrupted.';
        const retry = element('button','Retry');
        retry.onclick = () => refresh();
        loading.append(' ',retry);
        job.terminate();
        worker = undefined;
    };
    const clues = history.map(({word, pattern}) => ({word, pattern}));
    job.postMessage({words,short,survivors:survivors(),clues,pool,hard,effort});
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
async function load(name) {
    const response = await fetch(name);
    if (!response.ok) throw Error(name);
    return (await response.text()).trim().split(/\s+/).sort();
}
try {
    const lists = await Promise.all([load('words.txt'), load('short.txt'),
        fetch('opening.json').then(r => r.ok ? r.json() : null).catch(() => null)]);
    words = lists[0];
    short = new Set(lists[1]);
    // Only reuse the bundled opening when both dictionaries match its inputs.
    if (lists[2]?.algorithm === 'tail-v1' && lists[2].signature === dictionarySignature(words, lists[1])) openings = lists[2].modes;
    updateBoard();
} catch {
    $('status').textContent = 'Offline';
    $('hint').textContent = 'Could not load the dictionaries. Reload to retry.';
}
