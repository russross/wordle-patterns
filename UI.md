Wordle Hints user interface
===========================

The main screen keeps the six-row board and keyboard available while suggestions scroll between them. The player can type a word, inspect its predicted game lengths, set its observed colors, and explicitly submit it. Selecting a suggestion or changing its colors leaves the turn unrecorded. The rules behind counts, predictions, and accepted clues are specified in [Functional behavior](FUNCTIONAL.md).


Screen geometry and appearance
------------------------------

*   Center a light column, width min(100%, 540px), height 100 dynamic viewport units, minimum height 480px. Use a faint shadow on the lavender-gray page (#eeeef4), near-white playing surface (#fcfbff), dark text (#302e40), DM Sans with system sans-serif fallbacks and tabular numerals. Board counts, suggestion words and averages use monospace. At heights below the minimum the page can extend beyond the viewport.
*   Stack the header, board and hint strip, flexible results pane, then keyboard. The pale header has a bottom hairline, 14px horizontal padding, 8px gaps, minimum height 44px and top safe-area clearance. Place the small bold “Wordle Hints” title at left and the reset arrow, circled question mark and gear at right, in that order. Icons are purple 20px outline drawings with rounded strokes, named and titled “Start over”, “Help”, “Settings”. Reset acts immediately.
*   Board and results have horizontal insets clamped from 12px to 24px at 4vw. Center the board at up to 365px wide. Each row shares eight columns: 28px undo gutter, five equal flexible tiles, then Short and Long counts with minimum widths of 36px and 40px. Use 4px gaps and 4px vertical margins. Place the small count headings inside the first row above any values, leaving later rows aligned. Only committed rows display numbers, formatted with US thousands separators.
*   The hint/progress strip reserves 2.7em below the board, with centered muted 13px text. Search progress replaces the hint in this same space with a full-width purple progress element. The results area has a top rule and takes the remaining height. Only its focusable table viewport scrolls, with contained overscroll and a stable scrollbar gutter. Search status and action buttons sit below the scrolling content and above the keyboard.
*   At widths up to 370px use 12px header text, 6px inline header padding, 5px header gaps and 3px board gaps. Up to 350px shrink header gaps to 3px. At heights up to 640px tiles are 26px high, row margins 2px and the status strip 1.8em. Up to 520px tiles are 23px, keys 33px, keyboard padding 3px plus bottom safe-area accommodation, key-row margins 2px and table-cell vertical padding 3px.


Board, focus, and keyboard
--------------------------

Render all six rows from startup once the board is ready. Empty future tiles have a pale fill (#f0eff5), thin light border and 5px rounded corners. Empty tiles in the current row have white fill and a darker border. The first unfilled position has a 3px purple bottom edge. Tiles normally range from 27px to 38px high at 4.7vh, with uppercase 21px bold letters. Filled tiles use #686674 with white for gray, #e1b25f with dark brown for yellow, and #427e67 with white for green. Only occupied current tiles are buttons. Each occupied tile exposes the letter and color to assistive technology.

1. Type letters from left to right up to five, or click keyboard keys. Backspace removes the last letter. After each edit the solver keeps feasible colors and supplies forced colors using the entire long survivor list. The next blank takes the cursor. A click on a filled current tile cycles gray → yellow → green → gray, skipping unavailable colors. A forced tile stays put. Restore focus to that tile after redrawing without scrolling the page.
2. Clicking a suggestion replaces the entire draft, initializes colors from gray, applies feasibility, highlights the word, and focuses the board without scrolling the page. Editing colors alone leaves that word's prediction intact. The normal status text reads “Type a word, tap tiles to set colors, then press Enter.”
3. Enter checks length, dictionary membership and full feedback in order. The messages are “Enter five letters first.”, “This word is outside the long dictionary.” and “These colors leave no possible answer. Check the tiles.” Keep the draft for correction. The next edit or tile click restores the instruction. While a progress meter is shown it occupies the hint's place.
4. On acceptance, freeze the row and its counts, clear the draft, recolor the keyboard from committed history and refresh results. Put a ↩️ button labeled “Delete last guess” beside only the newest committed row. Undo drops that row and discards any current draft. Start over clears the entire board and draft. Both restore the appropriate keyboard evidence and suggestions.
5. On all green show “Solved in N guesses.” Otherwise after six accepted rows show “Six guesses entered.” Replace the suggestions with that message, disable all keyboard keys, remove the editable row and show “Undo the last row to revise the board.” Undo remains available even after a solve.

The keyboard sits on a pale #f1eff6 band with a top rule and 6px separation from results. Center three rows in QWERTYUIOP / ASDFGHJKL / Enter ZXCVBNM ⌫ order. Use white rounded keys, a heavier bottom edge, 4px gaps, letter keys up to 9.4% wide and heights clamped to 36–49px at 6vh. Enter and Backspace have 1.5 times the flex weight and a 15% width cap. Enter is purple with white lettering. Backspace has a pale tinted fill and accessible name “Backspace”. Respect the bottom safe area. Color each letter by its strongest recorded evidence anywhere on the board (green over yellow over gray). Draft evidence never colors the keyboard.

Physical input accepts either letter case, Backspace and Enter, preventing their default document actions when handled. Leave Ctrl, Meta and Alt combinations, input/select targets, and events inside an open modal to the browser. Enter on a focused non-keyboard button activates that control. Enter on a keyboard button submits the board. Use visible 3px purple focus outlines for buttons and inputs. Give the board, scroll region, keyboard and major sections accessible names.


Suggestion table and distribution
---------------------------------

Begin a live report with “Word” and “Patterns”. Show the heuristic candidates in their supplied order with “N patterns” in text. Display uppercase, centered, underlined purple monospace word buttons. Append an asterisk for a short-list word and reserve a space for other words. Each button announces “Use WORD as next guess”. For Mixed fallback, place “Mixed · shortlist exhausted, scoring long list” above the table. An empty completed Short report displays “No short-list answers remain.” when there are no rows and the search was not interrupted.

As each histogram arrives, move its row ahead of unscored rows and into its histogram rank. Ties prefer short words then alphabetical order. When any row has a histogram, switch to Word, a shared numbered turn axis, and Avg. Pending rows still show their pattern count across the two numeric columns. The header sticks to the top of the scroll region, above rows, with a solid pale background. Use 14px table text, 12px header text, 5px by 10px cell padding and fine horizontal separators.

*   The axis starts at total turn 1 and ends at recorded turns plus the longest displayed histogram length. Every row uses the same axis, including zero columns for turns already played and trailing zeros for shorter forecasts. Give each turn a minimum width of 22px. Let the viewport scroll horizontally when needed.
*   Each graph is a 36px-high button. Scale bar heights to the peak count **within the row**. A positive count gets at least 2px height. A zero gets an empty slot with a baseline. Print the exact count above a slot only when it represents strictly less than 20% of that row's total, including zeros. Turns 1–6 use #a4d87c, #78ca84, #49af75, #399c8a, #50adbf and #739dc9. From turn 7 use warm fills starting at HSL hue 24°, decreasing 7° per turn at 75% saturation and 65% lightness, with a red-brown outline.
*   Show the mean **total** turns to three decimal places, right-aligned inside a centered monospace field. Start at five characters and widen all fields together for larger values. The histogram ranking can put a larger average above a smaller one.
*   Shade the row matching a complete draft pale lavender (#eee7fa). Center it within the visible scroll area below the sticky header when highlighting or rescoring it. Preserve focus on the corresponding word across table rebuilds. Replace and move an individual scored row when it still fits the existing axis. A board refresh resets the scroll position. Replacing a temporary draft row resets to the top before centering the new match.
*   Word buttons work while searching. Graph buttons announce “Game lengths for WORD” and become actionable when the board report finishes or stops. Open a native modal with the uppercase word, the word's own short/long dictionary classification, the count and dictionary of the **scored solutions**, an ordered list of counts by total turn, and the three-decimal average. Keep leading zeros and trim trailing zeros after the last occupied turn. Capture the row's counts when building the graph. The dialog is at most 22rem or 90vw wide, rounded with a thin border and dark translucent backdrop. A click in the distribution dialog or on its backdrop dismisses it. Escape has native dialog behavior.


Loading, interruption, and recovery
-----------------------------------

The initial status is “Loading solver…”. Preparing the worker's first feedback table displays progress in dictionary rows. Cached opening suggestions can already be interactive during this preparation. Restoring a prepared worker uses the page's existing snapshot without showing the table-build meter. On an empty board the configured prefix of cached suggestions appears already scored in display rank.

A live board search uses a percentage meter and a “Stop search” button outside the scroll region. Publish finished rows as they arrive. Stop freezes the available results, enables completed graphs, and offers “Search stopped” with “Restart search” when idle. A complete dictionary draft missing from the report appears initially as a highlighted pattern-count row below the candidates. Evaluate it after board work finishes or stops, then move it into rank. Changing or clearing the draft removes its temporary result. A word appearing in the normal candidates gets one row.

During draft evaluation the meter's accessible name includes the word and the button still reads “Stop search”. Stopping this job shows “Evaluation stopped” and “Restart evaluation”. Restart targets that draft. If both jobs were interrupted, the stopped draft takes precedence in the idle status. Starting a new board, undoing a turn or changing a setting refreshes the board report. Stale worker messages must never repopulate the new board. Idle completion restores the hint and removes the search controls.

Worker load or runtime failure displays “Could not load or run the suggestion worker.” and a Retry button that refreshes the report and starts a worker. Page solver/module failure shows the specific loading message where available, otherwise “Could not load the solver code.”, hides progress and puts a reload Retry in the report area. An unavailable opening entry falls back to live search without an error dialog.


Help and settings
-----------------

Help and Settings open native full-viewport dialogs. Each has its own scrolling surface, centered content up to 38rem wide, 16px side padding, safe-area clearance and a sticky title bar with an autofocus X close button. The main board receives no typing while a dialog is open. Close through the title-bar button or native Escape. Help covers entering the board, counts and undo, candidate ranking, short-word stars, graphs and typed proposals. Its current description of “Effort” with default 12 reflects CLI terminology. The browser control is “Thinking time”.

Settings group controls in order: Mode, Dictionary, Suggestions, Thinking time. Show labeled radio rows with bold option names and explanations. Mode offers Normal, Hard (default) and Strict. Dictionary offers Short, Mixed (default) and Long. The range controls show both endpoints and a separate bold current value. Suggestions takes integers 1–32, default 10. Thinking time takes 1–16 approximate seconds per suggestion, default 2. Update the numeric output on input. Apply a committed change immediately with the dialog still open, preserving history and draft. Closing requires no Save action.

Persist pool, mode and suggestion count under the local storage key `settings`. Restore each independently when valid. When a valid mode is absent, map the legacy boolean `hard` to Hard or Normal. Invalid or inaccessible storage leaves the applicable defaults in place. Thinking time returns to 2 on reload. History, draft, highlighted suggestion and interruption state belong to the current page.
