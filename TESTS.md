Solver tests
============


Short dictionary, hard mode baseline
------------------------------------

The Rust solver played all 2,315 answers in `short.txt`, using the short list for guesses and applying hard-mode hints after each turn. At every board it took the first CLI suggestion, ranked by most feedback patterns, then lowest mean guesses to solve, then alphabetical order. The opener was **TRACE**.

| Turns | Solutions |
| ----: | --------: |
|     1 |         1 |
|     2 |       143 |
|     3 |     1,044 |
|     4 |       935 |
|     5 |       163 |
|     6 |        24 |
|     7 |         4 |
|     8 |         1 |
| Total |     2,315 |

The exhaustive run continued beyond the interactive six-turn limit to measure the full distribution. It solved 2,310 of 2,315 answers within six turns (99.78%) and used 8,154 guesses overall, for a mean of 3.522246 turns. The measured total matched the solver's predicted total.

`short.txt` SHA-256 `cec83dc8b1b0ed04318b3e2ab547355a07e9483c7e2bb426af997009fd5a26c9`


Heuristic and tiebreaker comparison
-----------------------------------

All runs used the same 2,315 answers, short-list guesses, and Hard Mode. Each run followed the first Rust CLI suggestion until solved. The selected heuristic and tiebreaker applied at every board, including simulated continuations. The worst-case tiebreaker minimized the longest continuation first, then minimized mean guesses. Remaining ties used alphabetical order.

| Turns | Patterns + mean | Patterns + worst | Minimax + mean | Minimax + worst |
| ----: | --------------: | ---------------: | -------------: | --------------: |
|     1 |               1 |                1 |              1 |               1 |
|     2 |             143 |              143 |            117 |             126 |
|     3 |           1,044 |            1,044 |            916 |             899 |
|     4 |             935 |              935 |          1,016 |             997 |
|     5 |             163 |              163 |            210 |             241 |
|     6 |              24 |               24 |             43 |              40 |
|     7 |               4 |                4 |              9 |               8 |
|     8 |               1 |                1 |              3 |               3 |
| Total |           2,315 |            2,315 |          2,315 |           2,315 |

| Measure           | Patterns + mean | Patterns + worst | Minimax + mean | Minimax + worst |
| ----------------- | --------------: | ---------------: | -------------: | --------------: |
| Opener            |           TRACE |            TRACE |          ARISE |           RAISE |
| Solved within six |           2,310 |            2,310 |          2,303 |           2,304 |
| Total guesses     |           8,154 |            8,154 |          8,442 |           8,463 |
| Mean turns        |        3.522246 |         3.522246 |       3.646652 |        3.655724 |

Use `cargo run --release -- --dict short --hard` for the baseline CLI rankings. The minimax and worst-case options were available for this comparison and have since been removed.


Mixed dictionary, hard mode comparison
--------------------------------------

The Rust solver used all long-list words as opening guesses and the same 2,315 short-list answers as the baseline. It followed the first CLI suggestion on each board until solved, including beyond turn six. All four runs kept Hard Mode enabled.

| Turns | Patterns + mean | Patterns + worst | Minimax + mean | Minimax + worst |
| ----: | --------------: | ---------------: | -------------: | --------------: |
| 1     |               1 |                1 |              0 |               0 |
| 2     |             120 |              119 |             81 |              81 |
| 3     |           1,085 |            1,084 |            943 |             933 |
| 4     |             927 |              930 |          1,086 |           1,094 |
| 5     |             152 |              152 |            180 |             186 |
| 6     |              24 |               23 |             23 |              20 |
| 7     |               5 |                5 |              2 |               1 |
| 8     |               1 |                1 |              0 |               0 |
| Total |           2,315 |            2,315 |          2,315 |           2,315 |

| Measure           | Patterns + mean | Patterns + worst | Minimax + mean | Minimax + worst |
| ----------------: | --------------: | ---------------: | -------------: | --------------: |
| Opener            |           TRACE |            TRACE |          OLATE |           OLATE |
| Solved within six |           2,309 |            2,309 |          2,313 |           2,314 |
| Total guesses     |           8,151 |            8,152 |          8,387 |           8,394 |
| Mean turns        |        3.520950 |         3.521382 |       3.622894 |        3.625918 |


Games that exceeded six turns
-----------------------------

The eight Hard Mode runs produced 48 game instances beyond six turns, across 18 distinct answers. A position was classified as forced sequential if it had at least three answers, every legal guess produced at most two buckets, and even the best split left a bucket of size one less than the answer count. Subsequent turns can only reduce the legal guess list, so after reaching such a position the solver can rule out at most one answer per guess along the largest branch.

| Configuration | Games beyond six | Reached a forced sequential position |
| ------------- | ---------------: | -----------------------------------: |
| short patterns/mean |                5 |                                    4 |
| short patterns/worst |                5 |                                    4 |
| short minimax/mean  |               12 |                                   12 |
| short minimax/worst |               11 |                                   11 |
| mixed patterns/mean |                6 |                                    4 |
| mixed patterns/worst |                6 |                                    4 |
| mixed minimax/mean  |                2 |                                    2 |
| mixed minimax/worst |                1 |                                    1 |

42 of 48 late games reached a forced sequential position, and all 10 eight-turn games did. The position was already present before turn four in 22 of those 42 games. Counting the green positions known when the position first appeared, 14 games had four greens, six had three, three had two, and 19 had one. The answer family can be tightly constrained even with few fixed positions because required letters and exact feedback act together.

**WATCH and PATCH.** In both patterns configurations and both dictionaries, TRACE gets yellow T, yellow A, and green C, leaving BATCH, CATCH, HATCH, LATCH, MATCH, PATCH, and WATCH. The short dictionary has 15 legal plays at that point and mixed has 31. Every play leaves at least six answers sharing a pattern. The first guess in the family reveals four greens for a miss, but the sequential restriction was already present on the board before that guess. In the mixed minimax runs, OLATE and its continuations enter a smaller family of four before turn four, so WATCH takes seven turns instead of eight.

**FOYER and POKER.** All six late games without a forced sequential position were in the _O_ER family under the patterns heuristic. In mixed mode, TRACE, SILER, and ROWER leave eight answers on turn four. HOMER produces four buckets, the maximum, with five answers in the largest. MOKER also produces four buckets and leaves at most four. A replay using MOKER and then resuming patterns + mean solves seven of those eight answers by turn six, versus six with HOMER. HOVER becomes the lone seven-turn solve on that branch. A smaller bucket can improve deadline performance while the remaining misses still depend on later splits.

**Next experiment.** Rank a guess by how many answers its continuations solve within the remaining turn budget. Use mean guesses as the secondary score and allow the deadline objective to override the bucket heuristic. A forced sequential branch with `n` answers and `r` turns left can contribute at most `min(n, r)` timely solves. Test the deadline objective on both dictionaries and report six-turn solves alongside mean turns. A penalty based only on the number of greens would miss 22 of the 42 forced cases, and maximizing deadline performance can also address the _O_ER cases where better splits remain legal.

Late-game traces
----------------

Each entry is `GUESS/feedback:remaining answers`, with 0 gray, 1 yellow, and 2 green. Identical paths and first forced positions are grouped across configurations. The forced turn is the next guess after entering that position.

| Answer (turns) | Configurations | Guess sequence | First forced turn and answers |
| -------------- | -------------- | -------------- | ----------------------------- |
| FOYER (7) | short minimax/mean | `ARISE/01001:100 RETRO/11001:19 MOWER/02022:8 COVER/02022:5 JOKER/02022:3 BOXER/02022:2 FOYER/22222:1` | 6 (3) BOXER, FOYER, GONER |
| FOYER (7) | short minimax/worst | `RAISE/10001:102 OUTER/10022:16 MOWER/02022:9 COVER/02022:5 JOKER/02022:3 BOXER/02022:2 FOYER/22222:1` | 6 (3) BOXER, FOYER, GONER |
| FOYER (7) | short patterns/mean, short patterns/worst | `TRACE/01001:113 RISEN/10020:30 LOVER/02022:8 MOWER/02022:4 JOKER/02022:2 BOXER/02022:1 FOYER/22222:1` | — |
| FOYER (7) | mixed patterns/mean, mixed patterns/worst | `TRACE/01001:113 SILER/00022:32 ROWER/02022:8 HOMER/02022:5 BONER/02022:3 JOKER/02022:1 FOYER/22222:1` | — |
| GONER (8) | short minimax/mean | `ARISE/01001:100 RETRO/11001:19 MOWER/02022:8 COVER/02022:5 JOKER/02022:3 BOXER/02022:2 FOYER/02022:1 GONER/22222:1` | 6 (3) BOXER, FOYER, GONER |
| GONER (8) | short minimax/worst | `RAISE/10001:102 OUTER/10022:16 MOWER/02022:9 COVER/02022:5 JOKER/02022:3 BOXER/02022:2 FOYER/02022:1 GONER/22222:1` | 6 (3) BOXER, FOYER, GONER |
| GRAZE (7) | short minimax/mean | `ARISE/12002:18 GRACE/22202:5 GRADE/22202:4 GRAPE/22202:3 GRATE/22202:2 GRAVE/22202:1 GRAZE/22222:1` | 3 (5) GRADE, GRAPE, GRATE, GRAVE, GRAZE |
| GRAZE (7) | short minimax/worst | `RAISE/11002:26 GRACE/22202:5 GRADE/22202:4 GRAPE/22202:3 GRATE/22202:2 GRAVE/22202:1 GRAZE/22222:1` | 3 (5) GRADE, GRAPE, GRATE, GRAVE, GRAZE |
| JOLLY (7) | short minimax/mean | `ARISE/00000:168 BLUNT/01000:14 DOLLY/02222:4 FOLLY/02222:3 GOLLY/02222:2 HOLLY/02222:1 JOLLY/22222:1` | 4 (4) FOLLY, GOLLY, HOLLY, JOLLY |
| JOLLY (7) | mixed patterns/mean, mixed patterns/worst | `TRACE/00000:246 SOILY/02022:9 DOLLY/02222:4 FOLLY/02222:3 GOLLY/02222:2 HOLLY/02222:1 JOLLY/22222:1` | 4 (4) FOLLY, GOLLY, HOLLY, JOLLY |
| MATCH (7) | short minimax/worst | `RAISE/02000:91 TANGY/12000:13 CAPUT/12001:5 BATCH/02222:4 HATCH/02222:3 LATCH/02222:2 MATCH/22222:1` | 4 (5) BATCH, HATCH, LATCH, MATCH, WATCH |
| PATCH (7) | short minimax/mean | `ARISE/10000:154 NATAL/02200:12 BATCH/02222:5 CATCH/02222:4 HATCH/02222:3 MATCH/02222:2 PATCH/22222:1` | 4 (5) CATCH, HATCH, MATCH, PATCH, WATCH |
| PATCH (7) | short patterns/mean, short patterns/worst, mixed patterns/mean, mixed patterns/worst | `TRACE/10120:7 BATCH/02222:6 CATCH/02222:5 HATCH/02222:4 LATCH/02222:3 MATCH/02222:2 PATCH/22222:1` | 2 (7) BATCH, CATCH, HATCH, LATCH, MATCH, PATCH, WATCH |
| POKER (7) | mixed patterns/mean, mixed patterns/worst | `TRACE/01001:113 SILER/00022:32 ROWER/02022:8 HOMER/02022:5 BONER/02022:3 JOKER/02222:1 POKER/22222:1` | — |
| POUND (7) | mixed minimax/mean | `OLATE/10000:154 CRONY/00120:9 GOWNS/02020:5 FOHNS/02020:3 BOUND/02222:2 MOUND/02222:1 POUND/22222:1` | 5 (3) BOUND, MOUND, POUND |
| SHAPE (7) | short minimax/mean | `ARISE/10012:29 HASTE/11102:6 SHADE/22202:5 SHAKE/22202:4 SHALE/22202:3 SHAME/22202:2 SHAPE/22222:1` | 3 (6) SHADE, SHAKE, SHALE, SHAME, SHAPE, SHAVE |
| SHAPE (7) | short minimax/worst | `RAISE/01012:20 HASTE/11102:6 SHADE/22202:5 SHAKE/22202:4 SHALE/22202:3 SHAME/22202:2 SHAPE/22222:1` | 3 (6) SHADE, SHAKE, SHALE, SHAME, SHAPE, SHAVE |
| SHAVE (8) | short minimax/mean | `ARISE/10012:29 HASTE/11102:6 SHADE/22202:5 SHAKE/22202:4 SHALE/22202:3 SHAME/22202:2 SHAPE/22202:1 SHAVE/22222:1` | 3 (6) SHADE, SHAKE, SHALE, SHAME, SHAPE, SHAVE |
| SHAVE (8) | short minimax/worst | `RAISE/01012:20 HASTE/11102:6 SHADE/22202:5 SHAKE/22202:4 SHALE/22202:3 SHAME/22202:2 SHAPE/22202:1 SHAVE/22222:1` | 3 (6) SHADE, SHAKE, SHALE, SHAME, SHAPE, SHAVE |
| SWORE (7) | short minimax/mean | `ARISE/01012:10 SCREE/20102:5 SHORE/20222:4 SNORE/20222:3 SPORE/20222:2 STORE/20222:1 SWORE/22222:1` | 3 (5) SHORE, SNORE, SPORE, STORE, SWORE |
| SWORE (7) | short minimax/worst | `RAISE/10012:10 SCREE/20102:5 SHORE/20222:4 SNORE/20222:3 SPORE/20222:2 STORE/20222:1 SWORE/22222:1` | 3 (5) SHORE, SNORE, SPORE, STORE, SWORE |
| TATTY (7) | short minimax/worst | `RAISE/02000:91 TANGY/22002:5 TABBY/22002:4 TACKY/22002:3 TAFFY/22002:2 TALLY/22002:1 TATTY/22222:1` | 3 (5) TABBY, TACKY, TAFFY, TALLY, TATTY |
| VAUNT (7) | short minimax/mean | `ARISE/10000:154 NATAL/12100:9 TANGY/12100:4 DAUNT/02222:3 HAUNT/02222:2 JAUNT/02222:1 VAUNT/22222:1` | 4 (4) DAUNT, HAUNT, JAUNT, VAUNT |
| VAUNT (7) | short patterns/mean, short patterns/worst | `TRACE/10100:53 SATIN/02101:5 DAUNT/02222:4 GAUNT/02222:3 HAUNT/02222:2 JAUNT/02222:1 VAUNT/22222:1` | 3 (5) DAUNT, GAUNT, HAUNT, JAUNT, VAUNT |
| WASTE (7) | short minimax/mean | `ARISE/10012:29 HASTE/02222:5 BASTE/02222:4 CASTE/02222:3 PASTE/02222:2 TASTE/02222:1 WASTE/22222:1` | 3 (5) BASTE, CASTE, PASTE, TASTE, WASTE |
| WASTE (7) | short minimax/worst | `RAISE/02012:9 CASTE/02222:5 BASTE/02222:4 HASTE/02222:3 PASTE/02222:2 TASTE/02222:1 WASTE/22222:1` | 3 (5) BASTE, HASTE, PASTE, TASTE, WASTE |
| WATCH (7) | mixed minimax/mean, mixed minimax/worst | `OLATE/00110:47 TACIT/12100:6 CAPOT/12001:4 BATCH/02222:3 HATCH/02222:2 MATCH/02222:1 WATCH/22222:1` | 4 (4) BATCH, HATCH, MATCH, WATCH |
| WATCH (8) | short minimax/mean | `ARISE/10000:154 NATAL/02200:12 BATCH/02222:5 CATCH/02222:4 HATCH/02222:3 MATCH/02222:2 PATCH/02222:1 WATCH/22222:1` | 4 (5) CATCH, HATCH, MATCH, PATCH, WATCH |
| WATCH (8) | short minimax/worst | `RAISE/02000:91 TANGY/12000:13 CAPUT/12001:5 BATCH/02222:4 HATCH/02222:3 LATCH/02222:2 MATCH/02222:1 WATCH/22222:1` | 4 (5) BATCH, HATCH, LATCH, MATCH, WATCH |
| WATCH (8) | short patterns/mean, short patterns/worst, mixed patterns/mean, mixed patterns/worst | `TRACE/10120:7 BATCH/02222:6 CATCH/02222:5 HATCH/02222:4 LATCH/02222:3 MATCH/02222:2 PATCH/02222:1 WATCH/22222:1` | 2 (7) BATCH, CATCH, HATCH, LATCH, MATCH, PATCH, WATCH |
| WATER (7) | short minimax/worst | `RAISE/12001:28 TAPER/12022:5 CATER/02222:4 EATER/02222:3 HATER/02222:2 LATER/02222:1 WATER/22222:1` | 3 (5) CATER, EATER, HATER, LATER, WATER |
| WILLY (7) | mixed patterns/mean, mixed patterns/worst | `TRACE/00000:246 SOILY/00122:7 BILLY/02222:4 DILLY/02222:3 FILLY/02222:2 HILLY/02222:1 WILLY/22222:1` | 4 (4) DILLY, FILLY, HILLY, WILLY |
| WILLY (7) | short patterns/mean, short patterns/worst | `TRACE/00000:246 SPINY/00102:13 FILLY/02222:4 BILLY/02222:3 DILLY/02222:2 HILLY/02222:1 WILLY/22222:1` | 4 (4) BILLY, DILLY, HILLY, WILLY |
| WOUND (7) | short minimax/mean | `ARISE/00000:168 BLUNT/00220:7 FOUND/02222:4 HOUND/02222:3 MOUND/02222:2 POUND/02222:1 WOUND/22222:1` | 4 (4) HOUND, MOUND, POUND, WOUND |


Greedy color-bucket experiments
-------------------------------

The Rust experiments used all 2,315 short-list answers and the same Hard Mode rules as the preceding tests. Short draws guesses from the short list. Mixed starts with all long-list guesses. Each score examines only the current guess and its immediate feedback buckets. The experiments used the existing Rust feedback and eligibility code in a temporary harness.

Let `B` be the number of buckets, `n` the size of a bucket, `k` the number of green and yellow tiles in that bucket’s feedback, and `P` the sum of `n(n - 1)/2` across buckets. Count a positive tile once, including repeated copies, using only the feedback from the guess being scored.

-   `patterns-pairs` maximizes `B` and then minimizes `P`. `pairs` minimizes `P` first. `weighted-pairs` multiplies each bucket’s pair count by `1 + max(0, k - 2)` before summing.
-   `three-*` subtracts the named fraction of a pattern for each answer above three in any bucket with `k >= 3`. `three-tie` keeps `B` primary and minimizes the maximum excess instead. `peak-half` subtracts half the maximum excess.
-   `four-half` uses the same rule as `three-half` with `k >= 4`. `scaled-quarter` uses `three-quarter` and multiplies excess by `k - 2`. `any-half` uses `three-half` across buckets of every color pattern.
-   `budget-quarter` and `budget-half` replace the size threshold of three with the number of turns left after the guess, with a floor of one.
-   Remaining ties favor more patterns, fewer unweighted pairs, a possible answer, then alphabetical order. Singleton boards play their answer; a non-splitting probe on a larger board is skipped.

The distribution lists exact turn counts starting at one. The forced column shows how many answer paths entered a forced sequential position of 3–16 answers, followed by how many of those paths exceeded six turns. The second sweep did not instrument this count.

Short dictionary
------------------

| Rule | Opener | Mean turns | Within six | Turn distribution | Forced paths / late |
| ---- | ------ | ---------: | ---------: | ----------------- | ------------------: |
| patterns-pairs | TRACE | 3.531749 | 2,307 | 1, 144, 1042, 922, 172, 26, 7, 1 | 152 / 7 |
| pairs | RAISE | 3.626782 | 2,301 | 1, 126, 953, 961, 221, 39, 11, 3 | 257 / 14 |
| weighted-pairs | RAISE | 3.623326 | 2,305 | 1, 126, 942, 982, 215, 39, 8, 2 | 185 / 10 |
| three-tie | TRACE | 3.531749 | 2,307 | 1, 143, 1042, 923, 175, 23, 6, 2 | 129 / 8 |
| three-quarter | FLIRT | 3.650972 | 2,307 | 1, 119, 875, 1060, 221, 31, 7, 1 | 125 / 6 |
| three-half | BUILT | 3.654428 | 2,308 | 1, 110, 886, 1048, 239, 24, 6, 1 | 124 / 5 |
| three-full | BUILT | 3.667819 | 2,309 | 1, 110, 850, 1088, 235, 25, 5, 1 | 114 / 6 |
| four-half | PARSE | 3.576242 | 2,308 | 1, 142, 969, 974, 192, 30, 5, 2 | 164 / 6 |
| scaled-quarter | FLIRT | 3.649244 | 2,308 | 1, 119, 874, 1063, 221, 30, 6, 1 | 127 / 5 |
| three-sixteenth | TRACE | 3.539525 | 2,304 | 1, 143, 1044, 912, 177, 27, 8, 3 | — |
| three-eighth | TRACE | 3.539525 | 2,304 | 1, 143, 1044, 912, 177, 27, 8, 3 | — |
| budget-quarter | DRAIN | 3.593089 | 2,307 | 1, 126, 960, 1000, 193, 27, 6, 2 | — |
| budget-half | DRAIN | 3.601296 | 2,306 | 1, 126, 954, 998, 197, 30, 7, 2 | — |
| peak-half | SLATE | 3.533045 | 2,307 | 1, 146, 1030, 939, 163, 28, 7, 1 | — |
| any-half | TRACE | 3.538229 | 2,306 | 1, 144, 1041, 917, 172, 31, 7, 2 | — |


Mixed dictionary
------------------

| Rule | Opener | Mean turns | Within six | Turn distribution | Forced paths / late |
| ---- | ------ | ---------: | ---------: | ----------------- | ------------------: |
| patterns-pairs | TRACE | 3.527430 | 2,309 | 1, 112, 1096, 916, 158, 26, 5, 1 | 137 / 5 |
| pairs | ROATE | 3.591793 | 2,310 | 0, 89, 1007, 1015, 174, 25, 4, 1 | 149 / 5 |
| weighted-pairs | RAISE | 3.632829 | 2,300 | 1, 95, 965, 1015, 188, 36, 12, 3 | 183 / 12 |
| three-tie | TRACE | 3.531749 | 2,308 | 1, 109, 1094, 920, 159, 25, 6, 1 | 138 / 4 |
| three-quarter | FLIRT | 3.638445 | 2,309 | 1, 100, 893, 1097, 196, 22, 5, 1 | 93 / 4 |
| three-half | BUILT | 3.639309 | 2,314 | 1, 87, 891, 1121, 198, 16, 1 | 65 / 1 |
| three-full | BUILT | 3.659179 | 2,314 | 1, 84, 863, 1142, 206, 18, 1 | 62 / 1 |
| four-half | PARSE | 3.552052 | 2,306 | 1, 114, 1027, 987, 161, 16, 8, 1 | 119 / 5 |
| scaled-quarter | FLIRT | 3.638445 | 2,309 | 1, 100, 893, 1097, 196, 22, 5, 1 | 93 / 4 |
| three-sixteenth | TRACE | 3.532181 | 2,308 | 1, 108, 1094, 921, 160, 24, 6, 1 | — |
| three-eighth | TRACE | 3.535205 | 2,305 | 1, 109, 1091, 923, 158, 23, 8, 2 | — |
| budget-quarter | DRAIN | 3.589201 | 2,308 | 1, 97, 1001, 1010, 173, 26, 6, 1 | — |
| budget-half | DRAIN | 3.598272 | 2,304 | 1, 97, 997, 1006, 177, 26, 9, 2 | — |
| peak-half | SLATE | 3.523542 | 2,308 | 1, 106, 1088, 955, 138, 20, 6, 1 | — |
| any-half | TRACE | 3.527862 | 2,309 | 1, 110, 1094, 922, 159, 23, 5, 1 | — |


In mixed mode, `three-half` reached 2,314 solves by turn six, five more than the greedy patterns control and the DP baseline. Forced paths fell from 137 to 65 versus the greedy control. The same half-point penalty without the color threshold matched the control’s six-turn count, so the color threshold mattered in that comparison. The six-turn gain came with 274 more total guesses than the DP baseline and 31 more than the existing mixed minimax + worst policy, which also solved 2,314 by turn six.

`peak-half` was the best mean-turn compromise among the tested color penalties in mixed mode. It used six more guesses than the DP baseline across all 2,315 games, with one fewer six-turn solve. In short mode, none of the greedy color penalties matched the DP baseline on either mean turns or six-turn solve count.


Capped penalties and one-position families
-----------------------------------------

This sweep used the same Hard Mode guess pools, 2,315 answers, and greedy tie rules as the previous sweep. For a bucket of size `n`, the capped rules subtract the named weight (half, full, or double) times `min(cap, max(0, n - 3))` from the pattern count. The cap is per bucket and applies to feedback with at least three green or yellow tiles. `any-cap-two-full` removes the color threshold. The family rules use the uncapped penalty only when all words in a bucket agree in four positions and differ in the fifth. `family-three-full` also requires three positive tiles. The distribution begins at turn one.

Short dictionary
------------------

| Rule | Opener | Mean turns | Within six | Turn distribution |
| ---- | ------ | ---------: | ---------: | ----------------- |
| control | TRACE | 3.531749 | 2,307 | 1, 144, 1042, 922, 172, 26, 7, 1 |
| cap-one-half | TRACE | 3.536069 | 2,304 | 1, 143, 1046, 916, 171, 27, 8, 3 |
| cap-two-half | PARSE | 3.580994 | 2,305 | 1, 142, 965, 976, 193, 28, 7, 3 |
| cap-four-half | FLIRT | 3.643197 | 2,308 | 1, 119, 881, 1059, 222, 26, 6, 1 |
| cap-two-full | FLIRT | 3.655292 | 2,309 | 1, 119, 865, 1066, 227, 31, 5, 1 |
| cap-four-full | BUILT | 3.658747 | 2,306 | 1, 110, 884, 1047, 240, 24, 7, 2 |
| cap-two-double | BUILT | 3.705400 | 2,307 | 1, 110, 827, 1062, 272, 35, 6, 2 |
| cap-four-double | BUILT | 3.723110 | 2,307 | 1, 110, 810, 1056, 294, 36, 6, 2 |
| any-cap-two-full | FLIRT | 3.656587 | 2,308 | 1, 119, 864, 1062, 237, 25, 5, 2 |
| family-half | TRACE | 3.530022 | 2,306 | 1, 144, 1044, 924, 168, 25, 7, 2 |
| family-full | CRATE | 3.539957 | 2,303 | 1, 142, 1043, 919, 170, 28, 9, 3 |
| family-double | CRATE | 3.542117 | 2,304 | 1, 142, 1036, 926, 171, 28, 8, 3 |
| family-three-full | CRATE | 3.539957 | 2,303 | 1, 142, 1043, 919, 170, 28, 9, 3 |


Mixed dictionary
------------------

| Rule | Opener | Mean turns | Within six | Turn distribution |
| ---- | ------ | ---------: | ---------: | ----------------- |
| control | TRACE | 3.527430 | 2,309 | 1, 112, 1096, 916, 158, 26, 5, 1 |
| cap-one-half | TRACE | 3.530886 | 2,308 | 1, 110, 1093, 921, 158, 25, 6, 1 |
| cap-two-half | CARTE | 3.548164 | 2,306 | 0, 117, 1053, 947, 165, 24, 8, 1 |
| cap-four-half | FLIRT | 3.643197 | 2,309 | 1, 100, 889, 1094, 203, 22, 5, 1 |
| cap-two-full | FLIRT | 3.644060 | 2,310 | 1, 99, 889, 1093, 205, 23, 5 |
| cap-four-full | BUILT | 3.659179 | 2,310 | 1, 85, 885, 1111, 202, 26, 5 |
| cap-two-double | BUILT | 3.662635 | 2,314 | 1, 83, 860, 1143, 209, 18, 1 |
| cap-four-double | BUILT | 3.681641 | 2,314 | 1, 82, 845, 1137, 226, 23, 1 |
| any-cap-two-full | MOGAR | 3.670410 | 2,308 | 0, 99, 861, 1097, 227, 24, 7 |
| family-half | TRACE | 3.526998 | 2,310 | 1, 114, 1090, 921, 158, 26, 4, 1 |
| family-full | CRATE | 3.534341 | 2,310 | 1, 113, 1081, 927, 159, 29, 5 |
| family-double | CRATE | 3.534773 | 2,310 | 1, 113, 1077, 932, 160, 27, 5 |
| family-three-full | CRATE | 3.534341 | 2,310 | 1, 113, 1081, 927, 159, 29, 5 |


Opener-only replay
------------------

Force the named first guess and use the original most-buckets + mean DP policy on all later boards. TRACE reproduces the baseline distributions exactly.

| Dictionary | Opener | Mean turns | Within six | Turn distribution |
| ---------- | ------ | ---------: | ---------: | ----------------- |
| short | TRACE | 3.522246 | 2,310 | 1, 143, 1044, 935, 163, 24, 4, 1 |
| short | CRATE | 3.534341 | 2,307 | 1, 143, 1041, 925, 168, 29, 6, 2 |
| short | FLIRT | 3.632829 | 2,310 | 1, 119, 888, 1060, 221, 21, 4, 1 |
| short | BUILT | 3.643197 | 2,310 | 1, 110, 894, 1059, 216, 30, 5 |
| mixed | TRACE | 3.520950 | 2,309 | 1, 120, 1085, 927, 152, 24, 5, 1 |
| mixed | CRATE | 3.529590 | 2,308 | 1, 121, 1077, 926, 155, 28, 6, 1 |
| mixed | FLIRT | 3.617279 | 2,311 | 1, 100, 905, 1115, 171, 19, 3, 1 |
| mixed | BUILT | 3.625918 | 2,314 | 1, 89, 907, 1117, 181, 19, 1 |

In mixed mode, the full one-position family penalty improved the greedy control from 2,309 to 2,310 six-turn solves and cut its worst case from eight to seven, at a cost of 16 guesses across all answers. The CRATE opener followed by the original DP policy solved only 2,308 by six, so the greedy policy’s gain requires changes after the opener. BUILT followed by the original DP policy tied the mixed minimax + worst policy on mean, six-turn solves, and worst case. The distributions differ. Using the capped color penalty on every board added guesses at the same six-turn success count.

In short mode, no greedy variant matched the original DP six-turn solve count. Forcing BUILT and then using DP kept the original 2,310 six-turn solves and cut the worst case from eight to seven, with a higher mean.


Trap-group splitting
--------------------

With the same 2,315 answers and Hard Mode rules, this test rebuilt trap groups from the remaining answers at each board. It used every choice of exactly three or four fixed positions, grouping words by the letters in those positions. Groups can overlap. Identical member sets count once even if multiple position masks identify them. The main run used groups of two or more words, and the sensitivity run required three or more. The two thresholds yielded 4,763 and 2,499 distinct groups, respectively, on the opening board.

-   **Minimize largest group bucket** minimizes the largest number of members of one trap group receiving the same feedback.
-   **Maximize average group spread** maximizes the unweighted mean of distinct feedback patterns per trap group. The number of groups is constant across guesses at one board, so the implementation maximizes the sum.
-   Both scores are greedy. Ties and boards without groups use the greedy control ordering of most overall patterns, fewest answer pairs sharing a bucket, answer before probe, and alphabetical order. The solver skips guesses with only one overall bucket on a board with multiple answers.

The turn distribution starts at one. Root maximum and root mean measure the largest within-group bucket and the mean patterns per group produced by that opener, respectively.

| Dictionary | Rule | Min group size | Opener | Mean turns | Within six | Turn distribution | Root maximum | Root mean |
| ---------- | ---- | -------------: | ------ | ---------: | ---------: | ----------------- | -----------: | --------: |
| short | control | 3 (measurement only) | TRACE | 3.531749 | 2,307 | 1, 144, 1042, 922, 172, 26, 7, 1 | 20 | 2.7411 |
| short | max-bucket | 2 | DWELT | 3.751188 | 2,313 | 1, 95, 748, 1140, 299, 30, 2 | 14 | 2.0577 |
| short | max-bucket | 3 | DWELT | 3.750324 | 2,313 | 1, 95, 750, 1138, 299, 30, 2 | 14 | 2.5050 |
| short | average-spread | 2 | REACT | 3.588337 | 2,308 | 1, 136, 953, 999, 186, 33, 5, 2 | 18 | 2.2442 |
| short | average-spread | 3 | REACT | 3.608639 | 2,310 | 1, 133, 908, 1037, 207, 24, 4, 1 | 18 | 2.7431 |
| mixed | control | 3 (measurement only) | TRACE | 3.527430 | 2,309 | 1, 112, 1096, 916, 158, 26, 5, 1 | 20 | 2.7411 |
| mixed | max-bucket | 2 | PLOTS | 3.634989 | 2,313 | 0, 81, 872, 1187, 163, 10, 2 | 14 | 2.1029 |
| mixed | max-bucket | 3 | PLOTS | 3.633261 | 2,313 | 0, 82, 874, 1184, 163, 10, 2 | 14 | 2.5770 |
| mixed | average-spread | 2 | TALER | 3.606479 | 2,311 | 0, 98, 929, 1098, 170, 16, 4 | 20 | 2.2530 |
| mixed | average-spread | 3 | TALER | 3.610367 | 2,313 | 0, 98, 918, 1109, 170, 18, 2 | 20 | 2.7587 |

With groups of at least three, minimizing the largest bucket reduced the opening maximum from 20 with TRACE to 14 with either DWELT or PLOTS. Total opening patterns dropped from 150 to 97 or 104, respectively. TRACE and REACT leave all seven -ATCH answers in a single bucket. DWELT, PLOTS, and TALER split that family into buckets of sizes 5, 1, and 1. TALER still leaves 20 members of the _O_ER group together.

Requiring at least three members increased six-turn solves for the spread heuristic in both dictionaries. In mixed mode, that variant matched the max-bucket rule on six-turn solves and worst-case turns while saving 53 guesses. The earlier mixed minimax + worst policy still solved one more answer by six, with 36 more guesses overall than average spread. In short mode, minimizing the largest group bucket added three six-turn solves over the original DP baseline and reduced the worst case by one, using 528 more guesses with groups of three or more.


Reject branches with late solves
--------------------------------

The former Rust `--reject N` option built the full most-buckets + mean baseline tree at the current board, including solves after turn six. At each board with a baseline miss, it first repairs the original guess’s continuations and then tries the remaining guesses among the top N baseline-ranked candidates. N includes the original guess. Candidate continuations run the same repair, and the board with the fewest misses wins, then the one with the lowest total guesses across its answers. Exact score ties retain the earlier baseline-ranked guess. Boards whose baseline already solves every answer on time keep that policy, as do boards with no turns left. The deadline counts rows already played.

All runs used Hard Mode and all 2,315 short-list answers. The distribution starts at one turn. The replay followed the selected guesses over the whole answer tree and checked observed misses and total guesses against predicted scores. Both N=1 runs reproduced the original baseline exactly.

| Dictionary | N | Opener | Mean turns | Within six | Max turns | Turn distribution | Late answers |
| ---------- | -: | ------ | ---------: | ---------: | --------: | ----------------- | ------------ |
| short | 1 | TRACE | 3.522246 | 2,310 | 8 | 1, 143, 1044, 935, 163, 24, 4, 1 | FOYER, PATCH, VAUNT, WATCH, WILLY |
| mixed | 1 | TRACE | 3.520950 | 2,309 | 8 | 1, 120, 1085, 927, 152, 24, 5, 1 | FOYER, JOLLY, PATCH, POKER, WATCH, WILLY |
| short | 10 | PARSE | 3.572786 | 2,314 | 7 | 1, 143, 954, 988, 205, 23, 1 | JOKER |
| mixed | 10 | SALET | 3.515335 | 2,315 | 6 | 0, 117, 1070, 965, 144, 19 | — |

The short-mode miss with N=10 was JOKER. The CLI replay played PARSE, TRIED, REVEL, CYBER, and MOWER. That left two solutions with one turn remaining. The solver played GONER on turn six and could play JOKER on turn seven. The mixed-mode N=10 run solved every answer within six and used 13 fewer guesses overall than the mixed baseline.


Rejection shortlist usage
-------------------------

A temporary instrumented replay counted unique boards where the baseline had a miss and the solver tried repairs. The count includes boards explored for alternatives that the final policy never plays. A full shortlist may include a guess that creates only one bucket, which the repair skips.

| Dictionary | Board set | Boards searched | Ten shortlisted | Ten evaluated | Rank 10 improved score |
| ---------- | --------- | --------------: | --------------: | ------------: | ---------------------: |
| Short      | All       |          10,863 |           8,833 |         7,464 |                      5 |
| Short      | Final     |              11 |              11 |            10 |                      1 |
| Mixed      | All       |           6,532 |           6,037 |         4,660 |                     14 |
| Mixed      | Final     |               6 |               6 |             6 |                      0 |

An improvement means the candidate beat the incumbent on misses, then total guesses. On the final mixed tree, the highest improving rank was nine, on one board. On the final short tree, it was ten, on one board.

The cap sweep reran the entire search at each N. Entries give six-turn misses and total guesses.

|  N | Short misses | Short guesses | Mixed misses | Mixed guesses |
| -: | -----------: | ------------: | -----------: | ------------: |
|  1 |            5 |         8,154 |            6 |         8,151 |
|  2 |            4 |         8,172 |            3 |         8,126 |
|  3 |            4 |         8,172 |            2 |         8,157 |
|  4 |            2 |         8,276 |            1 |         8,137 |
|  5 |            2 |         8,276 |            1 |         8,137 |
|  6 |            2 |         8,171 |            0 |         8,140 |
|  7 |            2 |         8,171 |            0 |         8,140 |
|  8 |            1 |         8,282 |            0 |         8,140 |
|  9 |            1 |         8,282 |            0 |         8,138 |
| 10 |            1 |         8,271 |            0 |         8,138 |

Short first reached one miss at N=8. N=10 kept one miss and saved eleven guesses versus N=9. Mixed first reached zero misses at N=6. N=9 saved two guesses versus N=8, and N=10 matched N=9 on both measures.


Rejection opening timings
-------------------------

Timings are wall-clock medians of three fresh processes on an Apple M4, using the already-built release binary, Hard Mode, and a blank input row to request opening suggestions. They include process startup and output. One process ran at a time. The baseline prints up to 20 suggestions and rejection prints its selected guess. Misses are the predicted number of the 2,315 answers exceeding six turns, with the baseline counts taken from the exhaustive replay above.

| Rejection limit | Short seconds | Short misses | Mixed seconds | Mixed misses |
| --------------: | ------------: | -----------: | ------------: | -----------: |
|             Off |         1.193 |            5 |         4.094 |            6 |
|               1 |         0.374 |            5 |         2.119 |            6 |
|               2 |         0.402 |            4 |         2.888 |            3 |
|               4 |         0.733 |            2 |         3.799 |            1 |
|               6 |         1.013 |            2 |         4.747 |            0 |
|               8 |         1.637 |            1 |         6.420 |            0 |
|               9 |         1.873 |            1 |         7.259 |            0 |
|              10 |         2.165 |            1 |         8.172 |            0 |
|              11 |         2.776 |            1 |             — |            — |
|              12 |         3.381 |            0 |        11.678 |            0 |

Mixed first reached zero misses at N=6, opening with SALET. Short first reached zero at N=12, opening with TRAIN. The N=12 predictions follow the same full-tree scoring used in earlier tests. The timing run did not separately replay each resulting game.


Tail-first search on recorded boards
-----------------------------------

This first sweep used an answer-count cutoff. Each board with fewer than K solutions searched all legal guesses. The current CLI and worker use the legal-guess cutoff described below. At or above K, the search tries up to N guesses from the most-buckets + mean baseline ranking. Both paths minimize the histogram lexicographically from the longest game down. Memoization keys include the remaining answer and legal-guess sets and are fresh per request. Turns already played shift the displayed histogram without changing the ranking. Non-splitting guesses are discarded, and a proven optimum or strictly worse partial histogram can end a search branch early.

Chrome 158 on an Apple M4 timed one fresh worker per board and config, from worker creation through result delivery. Dictionary fetches and opening calculations were outside the measured interval. The timer terminated jobs at 10 seconds. This is a selected stress sample, not a population latency estimate. All rows use Hard Mode. Eight histories cover 7 to 246 possible answers and one to three recorded guesses.

Each cell in the next table gives the sample median in milliseconds, then the maximum completed time, then the number of timeouts out of eight. The median substitutes 10,000 ms for a timeout. The default browser baseline returns up to 20 suggestions, while the tail path returns one.

| N | K | Short median / max / timeouts | Mixed median / max / timeouts |
| -: | -: | ---------------------------: | ---------------------------: |
| Baseline | — | 19 / 578 / 0 | 58 / 2,435 / 0 |
| 1 | 1 | 11 / 155 / 0 | 26 / 834 / 0 |
| 2 | 9 | 17 / 282 / 0 | 59 / 6,250 / 0 |
| 4 | 5 | 18 / 274 / 0 | 54 / 2,099 / 0 |
| 4 | 9 | 37 / 735 / 0 | 276 / 4,336 / 2 |
| 4 | 13 | 103 / 6,145 / 1 | 896 / 1,296 / 3 |
| 4 | 17 | 104 / 3,122 / 2 | 2,754 / 4,153 / 3 |
| 8 | 9 | 97 / 1,134 / 0 | 584 / 4,520 / 2 |
| 8 | 13 | 228 / 8,798 / 1 | 2,099 / 2,175 / 3 |
| 16 | 13 | 460 / 7,151 / 2 | 4,623 / 5,230 / 3 |

Selected board timings
----------------------

Times are milliseconds. Feedback digits use 0 for gray, 1 for yellow, and 2 for green.

| History | Answers | Short N=4 K=9 | Mixed N=1 K=1 | Mixed N=4 K=5 | Mixed N=4 K=9 |
| ------- | ------: | ------------: | ------------: | ------------: | ------------: |
| TRACE/00000 | 246 | 410 | 701 | 2,099 | >10,000 |
| SALET/00000 | 221 | 735 | 834 | 1,366 | >10,000 |
| TRACE/01001 | 113 | 165 | 85 | 346 | 4,336 |
| TRACE/10120 | 7 | 10 | 11 | 13 | 11 |
| TRACE/01001 SILER/00022 | 32 | 56 | 22 | 57 | 442 |
| TRACE/01001 SILER/00022 ROWER/02022 | 8 | 12 | 9 | 11 | 30 |
| TRACE/00000 SOILY/02022 | 9 | 9 | 8 | 10 | 12 |
| SALET/02001 | 29 | 18 | 29 | 51 | 110 |

Follow-up mixed timings
-----------------------

The SLATE/10100 and SALET/11000 boards had 14 and 17 answers and 2,524 legal guesses each. They stress the exhaustive cutoff independently of broad opening branches.

| Board | Answers | N | K | Milliseconds | Guess | Remaining-turn histogram |
| ----- | ------: | -: | -: | -----------: | ----- | ------------------------ |
| trace-gray | 246 | 2 | 5 | 1,083 | SHILY | 0, 70, 142, 32, 2 |
| salet-gray | 221 | 2 | 5 | 897 | DRONY | 0, 65, 139, 14, 2, 1 |
| trace-gray | 246 | 4 | 1 | 1,599 | MUILS | 0, 66, 150, 28, 2 |
| salet-gray | 221 | 4 | 1 | 1,311 | DRONY | 0, 65, 137, 17, 1, 1 |
| slate-14 | 14 | 4 | 1 | 20 | NASIS | 0, 13, 1 |
| salet-17 | 17 | 4 | 1 | 24 | CRAGS | 0, 14, 3 |
| trace-gray | 246 | 4 | 6 | 4,028 | MUILS | 0, 66, 150, 28, 2 |
| salet-gray | 221 | 4 | 6 | 1,412 | DRONY | 0, 65, 137, 17, 1, 1 |
| trace-gray | 246 | 4 | 7 | 4,923 | MUILS | 0, 66, 148, 31, 1 |
| salet-gray | 221 | 4 | 7 | 4,582 | DRONY | 0, 65, 137, 17, 1, 1 |
| trace-gray | 246 | 8 | 5 | 3,074 | MUILS | 0, 66, 148, 31, 1 |
| salet-gray | 221 | 8 | 5 | 2,238 | CORNI | 0, 65, 132, 22, 2 |
| slate-14 | 14 | 4 | 15 | >10,000 | — | — |
| salet-17 | 17 | 4 | 15 | 48 | CRAGS | 0, 14, 3 |
| slate-14 | 14 | 4 | 18 | >10,000 | — | — |
| salet-17 | 17 | 4 | 18 | >10,000 | — | — |

Search quality on the sampled boards
------------------------------------

Histograms below start at the next guess. TRACE/10120 leaves seven -ATCH answers and every tested exact strategy still requires up to seven more guesses. The recorded opening has already committed to that trap.

| Dictionary | N | K | Better than N=1 K=1 | Equal | Timeouts |
| ---------- | -: | -: | -----------------: | ----: | -------: |
| short | 2 | 9 | 3 | 5 | 0 |
| short | 4 | 5 | 6 | 2 | 0 |
| short | 4 | 9 | 6 | 2 | 0 |
| short | 4 | 13 | 5 | 2 | 1 |
| short | 4 | 17 | 4 | 2 | 2 |
| short | 8 | 9 | 6 | 2 | 0 |
| short | 8 | 13 | 5 | 2 | 1 |
| short | 16 | 13 | 4 | 2 | 2 |
| mixed | 2 | 9 | 5 | 3 | 0 |
| mixed | 4 | 5 | 7 | 1 | 0 |
| mixed | 4 | 9 | 5 | 1 | 2 |
| mixed | 4 | 13 | 4 | 1 | 3 |
| mixed | 4 | 17 | 4 | 1 | 3 |
| mixed | 8 | 9 | 5 | 1 | 2 |
| mixed | 8 | 13 | 4 | 1 | 3 |
| mixed | 16 | 13 | 4 | 1 | 3 |


Legal-guess cutoff
------------------

These experiments used the former Rust legal-guess cutoff. The Chrome worker’s experimental path also supports a legal-guess cutoff. Hard Mode shrinks the legal list as hints accumulate. In regular mode the legal list is constant, so the guess-count cutoff either applies to the entire search or never applies.

The table reports median and maximum completed milliseconds over ten boards per dictionary and setting, with timeouts at 10 seconds. The quality column counts improved tail scores against N=1 on the eight main histories only. Timings follow the same fresh-worker method.

| Dictionary | N | G | Median ms | Max completed ms | Timeouts | Improved on 8 main boards |
| ---------- | -: | -: | --------: | ---------------: | -------: | ------------------------: |
| short | 2 | 64 | 12 | 203 | 0 | 4 |
| short | 4 | 32 | 14 | 277 | 0 | 6 |
| short | 4 | 64 | 14 | 295 | 0 | 6 |
| short | 4 | 128 | 19 | 683 | 0 | 6 |
| short | 4 | 256 | 783 | 3,227 | 2 | 4 |
| mixed | 2 | 64 | 20 | 920 | 0 | 4 |
| mixed | 4 | 32 | 35 | 1,570 | 0 | 7 |
| mixed | 4 | 64 | 36 | 1,579 | 0 | 7 |
| mixed | 4 | 128 | 42 | 1,578 | 0 | 7 |
| mixed | 4 | 256 | 44 | 1,822 | 0 | 7 |

| Mixed board | Answers | N | G | Milliseconds | Guess | Remaining-turn histogram |
| ----------- | ------: | -: | -: | -----------: | ----- | ------------------------ |
| trace-gray | 246 | 2 | 64 | 870 | SHILY | 0, 70, 142, 32, 2 |
| salet-gray | 221 | 2 | 64 | 920 | DRONY | 0, 65, 139, 14, 2, 1 |
| rower | 8 | 2 | 64 | 8 | HOMER | 1, 2, 3, 2 |
| slate-14 | 14 | 2 | 64 | 15 | NASIS | 0, 13, 1 |
| salet-17 | 17 | 2 | 64 | 17 | CRAGS | 0, 14, 3 |
| trace-gray | 246 | 4 | 32 | 1,570 | MUILS | 0, 66, 150, 28, 2 |
| salet-gray | 221 | 4 | 32 | 1,308 | DRONY | 0, 65, 137, 17, 1, 1 |
| rower | 8 | 4 | 32 | 11 | MOKER | 0, 3, 4, 1 |
| slate-14 | 14 | 4 | 32 | 19 | NASIS | 0, 13, 1 |
| salet-17 | 17 | 4 | 32 | 23 | CRAGS | 0, 14, 3 |
| trace-gray | 246 | 4 | 64 | 1,579 | MUILS | 0, 66, 150, 28, 2 |
| salet-gray | 221 | 4 | 64 | 1,311 | DRONY | 0, 65, 137, 17, 1, 1 |
| rower | 8 | 4 | 64 | 11 | MOKER | 0, 3, 4, 1 |
| slate-14 | 14 | 4 | 64 | 19 | NASIS | 0, 13, 1 |
| salet-17 | 17 | 4 | 64 | 23 | CRAGS | 0, 14, 3 |
| trace-gray | 246 | 4 | 128 | 1,578 | MUILS | 0, 66, 150, 28, 2 |
| salet-gray | 221 | 4 | 128 | 1,309 | DRONY | 0, 65, 137, 17, 1, 1 |
| rower | 8 | 4 | 128 | 29 | MOKER | 0, 3, 4, 1 |
| slate-14 | 14 | 4 | 128 | 19 | NASIS | 0, 13, 1 |
| salet-17 | 17 | 4 | 128 | 23 | CRAGS | 0, 14, 3 |
| trace-gray | 246 | 4 | 256 | 1,822 | MUILS | 0, 66, 148, 31, 1 |
| salet-gray | 221 | 4 | 256 | 1,327 | DRONY | 0, 65, 137, 17, 1, 1 |
| rower | 8 | 4 | 256 | 29 | MOKER | 0, 3, 4, 1 |
| slate-14 | 14 | 4 | 256 | 19 | NASIS | 0, 13, 1 |
| salet-17 | 17 | 4 | 256 | 24 | CRAGS | 0, 14, 3 |

For the sampled Hard Mode boards, N=4 and G=128 is the best starting default from this sweep. It finished all 20 jobs, with maxima of 683 ms in short mode and 1,578 ms in mixed mode. Raising G from 64 to 128 improved two short-mode boards and one mixed-mode board. At G=256, two short-mode jobs hit the 10-second cutoff. N=2 and G=64 stayed below one second on all 20 boards and improved fewer tail scores.

With 14 answers and 2,524 legal guesses after SLATE/10100, N=4 and G=128 took 19 ms. An answer-count cutoff of K=15 enabled exhaustive search on that same board and timed out. For the seven -ATCH answers after TRACE/10120, exhaustive search still yields a longest game of eight total turns. That limit is already set by the recorded feedback.


Rust Hard Mode shootout
-----------------------

Each Rust release-build run replayed all 2,315 short-list answers through the selected policy, including games that went past six turns. Short mode used short-list guesses, and mixed used the long list. Tail used its defaults of N=4 and exhaustive search below 128 legal guesses. The harness checked each visited board against the solver’s prediction and both baseline histograms matched earlier runs.

Timings are wall-clock seconds from one batch on an Apple M4, with up to four jobs active. Opening time covers selection of the first guess, and full run includes the opening and replay of the entire answer tree. Each run reused its memo across the tree. The baseline timed choosing its top guess, so its time does not include producing the CLI’s other suggestions. The whole batch took 6.251 seconds after the harness was compiled.

| Dictionary | Policy | Opener | Opening s | Full run s | Mean turns | Within six | Max turns |
| ---------- | ------ | ------ | --------: | ---------: | ---------: | ---------: | --------: |
| short | Baseline | TRACE | 0.090 | 0.118 | 3.522246 | 2,310 | 8 |
| short | Reject 12 | TRAIN | 1.780 | 1.785 | 3.546436 | 2,315 | 6 |
| short | Tail | CRATE | 5.484 | 5.489 | 3.534341 | 2,312 | 7 |
| mixed | Baseline | TRACE | 0.534 | 0.668 | 3.520950 | 2,309 | 8 |
| mixed | Reject 12 | SALET | 6.052 | 6.070 | 3.513607 | 2,315 | 6 |
| mixed | Tail | SALET | 2.356 | 2.374 | 3.515767 | 2,314 | 7 |

| Turns | Short baseline | Short reject 12 | Short tail | Mixed baseline | Mixed reject 12 | Mixed tail |
| ----: | -------------: | --------------: | ---------: | -------------: | --------------: | ---------: |
| 1 | 1 | 1 | 1 | 1 | 0 | 0 |
| 2 | 143 | 136 | 142 | 120 | 117 | 115 |
| 3 | 1,044 | 1,018 | 1,007 | 1,085 | 1,077 | 1,045 |
| 4 | 935 | 946 | 976 | 927 | 957 | 1,012 |
| 5 | 163 | 185 | 165 | 152 | 143 | 133 |
| 6 | 24 | 29 | 21 | 24 | 21 | 9 |
| 7 | 4 | 0 | 3 | 5 | 0 | 1 |
| 8 | 1 | 0 | 0 | 1 | 0 | 0 |

Both rejection runs solved every answer within six. Short tail took seven on FOYER, VAUNT, and WATCH. Mixed tail took seven on MOUND. In mixed mode, rejection used 17 fewer guesses than baseline and five fewer than tail.


Tail with N=12 and K=1
~~~~~~~~~~~~~~~~~~~~~~

This Rust replay used a 12-guess shortlist with exhaustive search disabled, equivalent to the current default `--tail 12`. Use `--tail 1` to replay the baseline. The older rejection and exhaustive Rust flags have been removed. The two Hard Mode runs shared the machine and used the same harness as the shootout. Each replay matched its predicted histogram.

| Dictionary | Opener | Opening s | Full run s | Mean turns | Within six | Turn distribution |
| ---------- | ------ | --------: | ---------: | ---------: | ---------: | ----------------- |
| short | TRAIN | 3.517 | 3.521 | 3.569762 | 2,315 | 1, 136, 945, 1021, 200, 12 |
| mixed | SALET | 8.378 | 8.396 | 3.529158 | 2,315 | 0, 116, 1023, 1017, 153, 6 |

Both runs matched rejection at N=12 on six-turn coverage. Tail produced fewer six-turn games in both dictionaries, while rejection used fewer guesses overall.
