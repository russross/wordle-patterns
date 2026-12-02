Wordle Hints functional specification
=====================================

The player supplies guesses and feedback from an external game. The solver maintains every answer consistent with that evidence and predicts how many guesses each suggested move would take across the selected answers. Every target carries equal weight. The six-turn limit applies to recording the player's game. Predictions run until every target is solved.


Words, feedback, and recorded turns
-----------------------------------

Use the supplied five-letter lowercase ASCII dictionary. Its first alphabetically increasing run contains the 2,315 short words. The second increasing run contains the additional words, bringing the long dictionary to 14,855. The first descending adjacent pair identifies the boundary. Dictionary order breaks ties throughout the search.

1. Compare guess to answer at all five positions. Reserve exact matches as green and consume those copies from the answer.
2. Visit the remaining guess positions from left to right. Award yellow and consume one available matching copy, or award gray when none remains. For example, guessing APPLE against ALLEY gives green, gray, gray, yellow, yellow. Guessing EERIE against SERVE gives gray, green, green, gray, green.
3. Encode gray, yellow, green as 0, 1, 2 in base three, most significant tile first. The positional weights are 81, 27, 9, 3, 1. All gray is 0 and all green is 242. Feedback is directional.
4. Accept a completed row only for a long-dictionary guess whose entire pattern occurs against at least one previous survivor. Retain exactly those matching answers. A gray duplicate of a colored letter can cap its multiplicity while allowing the letter elsewhere. Membership and letter-presence screens alone cannot decide a match.
5. Append the guess, feedback and survivor counts. Short counts include short survivors and Long counts include all survivors, including the short ones. A single remaining answer still requires an all-green guess to win. All green ends the game, including on turn six. Otherwise six recorded guesses end it. Undo removes exactly the newest clue and restores the preceding possibilities. Reset restores the empty puzzle and current settings.

Recording accepts probes outside the configured suggestion pool and moves inconsistent with the selected guessing rules, provided their feedback passes step 4. An invalid row consumes no turn. Pool or rule changes reinterpret the complete history for the next search and preserve all recorded rows and counts.


Choosing guesses and targets
----------------------------

Apply every clue to the full answer list. Separately determine which guesses the rules allow, then apply the dictionary choice.

| Rules  | Eligible guesses after clues |
| ------ | ---------------------------- |
| Normal | Every dictionary word. |
| Hard   | Satisfy every row's green positions. For each row separately, reserve those green copies then require one additional copy for each yellow in that row. A yellow may occupy its original position. Grays impose no restriction. Repeated evidence across rows does not add the requirements together. |
| Strict | Every guess that would produce every recorded pattern if it were the answer. |

| Pool  | Guess from eligible words | Score against |
| ----- | ------------------------- | ------------- |
| Short | Short words               | Short survivors. An empty shortlist yields no suggestions. |
| Mixed | Long dictionary           | Short survivors while any exist. When the last disappears, score all long survivors and report fallback. |
| Long  | Long dictionary           | All long survivors. |

Apply the same rules after each simulated feedback outcome. Once search targets have been selected, descendants partition those targets. In Mixed + Strict a long-only word can remain an eligible probe even when every scored answer is short. Undo can end Mixed fallback. A star always denotes short dictionary membership regardless of eligibility as an answer on this board.


Selecting and scoring suggestions
---------------------------------

1. For each eligible guess, partition targets by exact feedback. Rank by decreasing number of occupied patterns (including all green), then increasing sum of squared bucket sizes (excluding all green), then dictionary order. With multiple targets, discard guesses producing only one pattern. Keep up to the requested suggestion count. With one target, suggest that word alone. With zero, return no rows. An explicitly proposed dictionary word can be evaluated directly even if this selection would exclude it.
2. A histogram entry at index zero counts targets solved by the proposed guess itself. For each occupied unsolved bucket, choose its best continuation, shift that continuation's histogram one position to the right and add it. A singleton unsolved bucket contributes one solve on the next turn. Thus two distinct targets separated by a probe outside the pair contribute [0, 2]. Guessing either target gives [1, 1].
3. At each unresolved child board use the same heuristic ranking, considering up to **effort** candidates independently of the root suggestion count. Effort 1 follows the top heuristic continuation. Use the selected metric for continuations and final root rows. Minimize long games compares from the longest turn backward, preferring fewer at the first difference. Maximize short games compares from the shortest turn forward, preferring more at the first difference. For final root rows it compares cumulative solves from the end of the second available turn, preferring more immediate solves if every cumulative total ties. It compares from the first available turn when choosing simulated continuations. Minimize average game compares count-weighted sums for the same target population. Maximize wins, then short games first prefers fewer games lasting seven or more total turns. When those counts tie, it uses the same cumulative comparison and immediate-solve tiebreaker. Continuation memoization for Maximize wins, then short games includes the number of turns played, including simulated guesses. Metric ties favor the earlier dictionary word.
4. Histograms include zero bins before or between occupied turns and end at the last occupied turn. Their sum equals the scored target population. For a history of length H, bin i (zero based) corresponds to total turn H+i+1. Report the count-weighted mean of those total turns to three decimal places. A game beyond turn six contributes its actual length.
5. Equivalent search shortcuts must preserve these counts. With four greens in Hard or Strict, a bucket of k unsolved answers takes one solve at each of the next k turns. For a two-answer child with both answers legal the optimal continuation gives [1, 1]. A memoized continuation may be reused across roots of the same search when both its answer set and effective legal guesses agree. Two identical target sets reached with different hard constraints can need different continuations.

Search progress apportions the root range by each candidate's occupied pattern count. Within a root, visit unsolved groups largest first, breaking ties by pattern code. Subdivide a tracked range equally among its groups or candidate guesses when it spans at least two integer percentage boundaries. A finished root publishes its complete histogram independently of the final sorted list.


Browser board and search lifecycle
----------------------------------

The board starts empty on each page load. Draft editing and answer filtering use local dictionary metadata and direct feedback. A separate worker prepares one feedback byte per ordered pair (guess row, answer column) and reports every 100 completed rows. Start preparation alongside loading the page solver and the opening cache. Cached opening results can display while preparation continues. Keep a page-lifetime copy of the completed table so a replacement worker can restore it without repeating the build.

For a typed prefix, compute possible colors per occupied position over **all long survivors**. For each answer, evaluate the prefix twice, filling the remaining positions first with nonmatching blanks and then with the answer's own suffix. These bound the copies available for yellows after future greens. Union the colors seen at each position. A full five-letter guess needs only its actual feedback against each answer. After a letter edit keep each previous tile color where possible, otherwise choose the lowest allowed color. New letters start at gray before this correction. Masks are independent per tile. The submit-time whole-pattern check catches impossible combinations.

A board refresh discards its old report, temporary proposal and pending board job. Reconstruct guesses and targets from the recorded clues and current settings. Completed games bypass suggestion work. At most one worker job runs at once. A pending board job takes priority over a draft. Publish the initial heuristic candidates, then each finished histogram, then the final result. Stopping preserves finished histograms and unscored candidates. Restarting a board search replans the current board. Replacing an active search terminates its worker and ignores messages from the superseded instance.

A complete dictionary draft already present in the report uses that row. Otherwise append a temporary proposal with the number of patterns over the current targets and queue its evaluation if that count is positive. This can take the report one row above the requested count. Scoring fixes the first guess to the draft and applies the board rules to continuations. A changed draft removes its temporary row and cancels an active evaluation for that word. If the board candidate batch includes the draft, drop the redundant evaluation. A pending draft may run after a board search is stopped. Stopping the evaluation leaves the proposal available for a separate restart.

Browser thinking time selects one continuation width for a search. Consider 64, 32, 16, 8, 4, 2, 1 in that order and take the first whose estimated seconds per suggestion fit the setting, with 1 as the floor. Ordinary board jobs with at most two targets or no roots use 1. Estimates use mode-specific Chrome fits, legal and answer counts, width, root order, distinct patterns and unsolved squared bucket sizes. Combine one third of the mean forecast over all roots with two thirds over the first three in normalized 4:3:2 weights (truncate and renormalize for fewer roots). The search runs to completion at the chosen width unless interrupted. Live-board drafts reuse the selected effort. A draft without a board effort gets a fresh estimate from its own partition. On a cached opening, each uncached draft uses the cold single-word fit for its pool and mode. The calibration and measurements are described in [Suggestion timing](TIMING.md).


Opening data and offline maintenance
------------------------------------

On an empty web board read the existing opening data in openings.json, a flat array of sets keyed by `dictionary`, `mode` and `metric`. Each set holds a `suggestions` array in **heuristic candidate order**. Take the requested prefix first, then order that prefix by histogram for display. A smaller suggestion count can therefore exclude a word that would win among a larger set. Thinking time does not invalidate these scores.

Use an entry if it has at least the requested number of rows and every row in the whole entry has a five-letter lowercase ASCII word and an array of nonnegative safe-integer counts with at least one positive count. A missing, short or malformed entry, HTTP failure, invalid JSON or five-second fetch timeout leads to live scoring for that board. The web app treats the cache as read-only. Cache maintenance is manual and offline. Its format has no version or algorithm identifier.

The explicit native `--web-openings` operation scores the selected pool, rules and metric with the requested root count and effort (both default 32 here). Replace or append the matching suggestion set in the working directory's openings.json, preserving unrelated fields and entries. Create a missing file and reject invalid JSON or a nonarray root. After scoring, lock a persistent sidecar file while rereading and updating the cache, so concurrent processes preserve each other’s changes. Save the complete JSON beside the destination and rename into place only after successful writing. Store lowercase words and relative-turn histograms, one record per line. The manual batch script requests 32 roots throughout, effort 64 for Short and Mixed, and effort 32/24/16 for Long Strict/Hard/Normal respectively. For each metric it runs the Short and Mixed combinations concurrently and waits for the batch; it then runs Long combinations sequentially across metrics. On exit it stops and waits for its workers before removing the lock file.


Terminal session
----------------

Start in Mixed, Hard, with 10 suggestions and effort 12. Select a dictionary with `--short`, `--mixed`, `--long` or `--dict` / `--dictionary` plus its name. Specify the pool once. Rules accept `--normal` (alias `--no-hard`), `--hard` and `--strict`, with the last selection effective. Suggestions and effort take positive integer values. Value-taking options support a following argument or an equals sign. Help uses `-h` or `--help`. Startup argument errors go to stderr with failure status. EOF ends the session.

*   Select scoring with `--shortwins` (default), `--minlong`, `--maxshort` or `--minmean`. The matching interactive commands use a dollar sign prefix.
*   Print dictionary sizes, active settings and input guidance, then prompt for the next numbered guess or show the finished prompt. Ordinary startup waits for input. An empty or whitespace-only line enables suggestions immediately and after subsequent accepted changes. Undo and reset preserve this preference.
*   Parse exactly five letters with inline feedback. Uppercase ASCII marks green, lowercase gray, and a dot or single literal space followed by lowercase marks yellow. Ignore trailing whitespace. Leading spaces can encode yellow. For example, `aR.isE` records ARISE with tiles gray, green, yellow, gray, green. Distinguish malformed rows, unknown words and patterns with no survivor, and reprompt without changing the game.
*   After a valid guess show the turn-by-turn Short and Long counts. On a terminal render lowercase letters colored gray, yellow and green. For redirected output retain the entered feedback notation. Announce a solve or six used turns and accept revision commands. Each suggestion report names the pool and target count, indicates Mixed fallback when needed, and prints words with a leading short-list star, mean total turns and numbered turn=count pairs.
*   Commands `$short`, `$mixed`, `$long`, `$normal`, `$hard`, `$strict`, `$suggestions N` and `$effort N` change scoring in place. Selecting the already active pool skips recomputation. `$undo` restores the preceding board or reports an empty history. `$reset` clears history and any proposed opener. Invalid commands or counts leave the session available.
*   One `--start WORD` at startup or `$start WORD` on an empty board enables suggestions and evaluates only that opener. Look up five ASCII letters case-insensitively in the full dictionary. Recording feedback or resetting clears the opener. Undoing the first recorded row does not restore it. Opening generation excludes `--start`. Only opening generation accepts `--progress`, which reports root, feedback group and first continuation on stderr.
