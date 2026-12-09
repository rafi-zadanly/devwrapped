# How every number is computed

gitreel promises that every number on a card can be traced back to your git
history. This page is the contract. If the code and this page disagree, that is
a bug.

Run `gitreel --json` to see every computed value for your own data.

## Which commits count

A commit counts when **all** of these are true:

1. It is reachable from any ref in the repo (local branches, remote-tracking
   branches, tags, `HEAD`).
2. It has **at most one parent**. Merge commits carry no work of their own.
3. Its **author** email belongs to you, after applying the repo's `.mailmap`.
   Your emails are collected from `user.email` in the git config of every
   scanned repo (global, plus repo-local), plus every `--email` you pass.
   Matching ignores case.
4. Its **author date**, in the time zone recorded in the commit, falls in the
   chosen period: the year, or the month (`--month`) or quarter (`--quarter`).
   Everything below says "year"; with a month or quarter, read that instead.

Each commit id counts once, even when the same commit sits in several clones or
forks. A rebased or cherry-picked copy gets a new id but keeps its author, author
time and subject; such copies count once too.

Commits under your `user.name` with an email that is not yours are **not**
counted. gitreel tells you about them and prints the `--email` flags to add.

## Time and dates

All times use the **author time with the UTC offset stored in the commit**,
not your machine's current time zone. A commit made at 01:30 in Jakarta on
Jan 1 counts as Jan 1, 01:30, even though it was still Dec 31 in UTC.

| Value | Rule |
| --- | --- |
| Commits per day | commits ÷ days from Jan 1 up to today (or Dec 31 once the year is over) |
| Active days | days with at least one commit |
| Longest streak | most consecutive calendar days with at least one commit |
| Busiest day | day with the most commits; ties go to the earlier day |
| Peak hour, peak weekday | most commits; ties go to the earlier hour or day |
| After 10 p.m. | commits from 22:00 to 04:59 |
| Early bird | commits from 05:00 to 08:59 |
| Office hours | Monday–Friday, 09:00 to 17:59 |
| Weekend | Saturday and Sunday |
| Latest night commit | the commit deepest into the night, counting 22:00 as early and 04:59 as latest |
| First and last commit | the earliest and latest commit of the year; the last one is shown only when it is a different commit |

## Words

Only the **subject line** (first line of the message) is used.

- Conventional commit prefixes such as `feat(api)!:` are removed first.
- Text is lowercased and split on anything that is not a letter, digit, `'` or `-`.
- Tokens are dropped when they are shorter than 3 or longer than 24
  characters, only digits, look like a hash (7+ hex characters) or a version
  (`v1.2.3`).
- English and Indonesian stopwords and git noise (`merge`, `branch`, …) are dropped.
- Fix words are dropped from the favorite word because they get their own count.

**Fix commits**: subjects with a conventional `fix:` or `hotfix:` type, or any
of the words `fix`, `fixes`, `fixed`, `fixing`, `fixup`, `hotfix`, `bugfix`,
`quickfix`, `perbaiki`, `perbaikan`.

### Most desperate commit

Each subject gets a score:

| Signal | Points |
| --- | --- |
| 12 characters or fewer | +2 |
| 13–25 characters | +1 |
| more than 50 characters | score is 0, careful messages are not desperate |
| all capitals (3+ letters) | +2 |
| each `!` (up to 3) | +1 |
| a `?` | +1 |
| a repeated word (stopwords ignored) | +2 |
| each word like `please`, `why`, `again`, `finally`, `tolong`, `coba` (up to 3) | +1 |
| committed between 00:00 and 04:59 | +2 |

Scores of 4 or more qualify. The highest score wins; on a tie the later commit
wins. During `export` you can pick any of the top five instead.

### Commit mood

Each subject gets a mood score: +1 for each win word, −1 for each struggle
word, kept between −2 and +2. Most subjects score 0.

- **Win words**: `feat`, `feature`, `finally`, `works`, `working`, `done`,
  `ship`, `shipped`, `ships`, `release`, `released`, `launch`, `launched`,
  `clean`, `cleanup`, `polish`, `improve`, `improved`, `faster`, `perf`,
  `simplify`, `simplified`, `stable`, `complete`, `completed`, `yay`, `nice`,
  `great`, `love`, `akhirnya`, `beres`, `selesai`, `berhasil`, `rapi`, `mantap`.
- **Struggle words**: the fix words above, plus `bug`, `bugs`, `broken`,
  `break`, `breaks`, `crash`, `crashes`, `crashed`, `error`, `errors`,
  `fail`, `fails`, `failed`, `failing`, `failure`, `flaky`, `wrong`, `typo`,
  `stuck`, `hack`, `hacky`, `workaround`, `revert`, `again`, `why`, `please`,
  `pls`, `plz`, `help`, `oops`, `ugh`, `wtf`, `argh`, `damn`, `dammit`,
  `kenapa`, `tolong`, `rusak`, `gagal`, `salah`.

A commit with a positive score counts as a win, a negative one as a struggle.
The slide needs at least **10** of them, on at least **4** weeks (days for a
month).

The arc has one point per 7 days from the first day of the period (per day
for a month), up to today. A point is the average score of every commit in it
and in the points just before and after, so one odd commit does not make a
storm. Points without commits stay empty; on the card, a gap of three or more
empty points breaks the line instead of drawing a mood nobody had.

**Best week** and **rock bottom** are the highest point above zero and the
lowest below it; the first wins ties. Each quotes the commit in that point
with the highest (or lowest) score, if one leans the same way.

| Forecast | Rule |
| --- | --- |
| Mostly sunny | at least 60% of the points are above zero |
| Stormy | at least 60% of the points are below zero |
| Sun and storms | anything else |

## Lines added and deleted

Each counted commit is diffed against its **first parent** (or the empty tree
for a root commit), with rename detection (50% similarity, like `git diff -M`),
so a moved file counts only the lines that changed. A file is skipped when:

- it is binary,
- it is a lockfile (`Cargo.lock`, `package-lock.json`, `yarn.lock`,
  `pnpm-lock.yaml`, `go.sum`, `poetry.lock`, … and any `*.lock`),
- it is minified or generated output (`*.min.js`, `*.min.css`, `*.map`, `*.snap`, `*.svg`,
  protobuf and Dart codegen, `*.designer.cs`, `*.pbxproj`),
- it is data or translations (`*.csv`, `*.tsv`, `*.po`, `*.pot`, `*.ipynb`),
- it lives in a build or vendor folder (`node_modules`, `vendor`, `dist`,
  `build`, `out`, `.next`, `.nuxt`, `coverage`, `target`, `generated`,
  `__generated__`, `third_party`, `bower_components`, `venv`, `site-packages`,
  `Pods`), or in a hidden folder such as `.yarn`, `.next` or `.agents` (except
  `.github`, `.gitlab` and `.circleci`),
- it changed by more than **5,000 lines** in a single commit (almost always
  generated code, vendored code or a data dump).

A commit that changes more than **10,000 lines** in total counts as a commit,
but its lines are left out: that is an import, a scaffold or a mass move, not
something typed.

The **delete ratio** is deleted ÷ added. The **cleanup quarter** is the quarter
with the highest ratio.

`--fast` skips this step entirely; the line counts and language slides then have no data.

## Repos

- **Favorite**: most counted commits; ties sorted by name.
- **Gone quiet**: not the favorite, at least 5 commits this year, and no commit
  in the last 60 days before the end of the period. Among those, the one with
  the most commits.

## Languages

Languages come from file extensions of the lines **added**. Markdown, JSON,
YAML and TOML count toward line totals but not toward the language story. The
journey compares the top language of the first and last quarter that have data.

## Collaborators

- **Co-authors**: names in `Co-authored-by:` trailers of your commits.
- **Same repos**: other people's non-merge commits in the same year, in repos
  where you did real work: **5 commits or more**, or **20% or more** of the
  year's commits there. Only their commits between your first and last commit
  in that repo count. A pull request to someone else's project therefore does
  not make its maintainers your teammates. In a fork (a repo with an
  `upstream` remote) the commit count is not enough: you need 20% of the
  year's commits, since open source contributors often send many commits to a
  project they do not run.

Bots and coding agents (`[bot]`, dependabot, renovate, Claude, Copilot,
Codex, Devin, Aider, …) are not collaborators and are left out.

## Compared to last year

The scan also reads your commits from the year before (or the month or
quarter before), with the same rules but without line counts. The commits slide and the summary show the change in
commit count, such as `+38% vs 2025`. The archetype slide adds the change in
active days, longest streak and active repos. There is no comparison when the
year before has no commits.

## Biggest month and longest break

- **Biggest month**: most commits; ties go to the earlier month. Not shown
  for a single month.
- **The comeback**: the longest gap between two active days, shown only when it
  is **14 days or more**. "Back on" is the first active day after the gap, and
  the first-week count covers that day and the 6 days after it.

## Big moments

- **Biggest addition / deletion**: your commit with the most lines added, and
  the one with the most lines deleted, using the line rules above. Each needs at
  least **200 lines**. One commit is never both; ties go to the later commit.
- **The file you couldn't leave alone**: the path (within one repo) changed in
  the most of your commits, if that is **10 commits or more**. Excluded files
  (lockfiles, build output, vendored code) never count, and neither do
  housekeeping files that change with every dependency bump or release:
  `package.json`, `Cargo.toml`, `pyproject.toml`, `requirements.txt`, `go.mod`,
  `composer.json`, `Gemfile`, `pubspec.yaml`, `build.gradle`, `pom.xml`,
  `README.md`, `CHANGELOG.md` and `.gitignore`.

## Shipped

- **New projects**: repos whose root commit (a commit with no parent) is yours
  and falls in the year.
- **Releases**: tags that point at one of your commits from the year. A tag
  copied into several clones counts once.
- **Commits by type**: the Conventional Commits prefix (`feat:`, `fix(ui):`,
  …), shown only when **30% or more** of your commits use one. Variants are
  folded together: `feature` → `feat`, `hotfix` → `fix`, `doc` → `docs`,
  `tests` → `test`, and `build`, `ci`, `deps`, `release` → `chore`.

## Fun facts

The slide appears when at least **two** of these facts have data.

| Fact | Rule |
| --- | --- |
| Rapid fire | most of your commits inside any 60-minute window, at least 5 |
| Time zones | distinct UTC offsets recorded in your commits, shown at 2 or more; offsets an hour apart count as one, since daylight saving moves a place by an hour |
| Holidays | New Year's Day, Valentine's Day, April Fools' Day, Halloween, Christmas Day or New Year's Eve with a commit |
| Reverts | subjects starting with the word `Revert` (`Revert "…"`, `revert:`, `revert(scope):`) |
| WIP | subjects containing the word `wip` |

## Eras

Only for a whole year, and only for the months up to today. Each commit
belongs to the programming language with the most lines in it (the same
languages as the language journey); commits without one are left out.

gitreel tries every way to cut the months into one to four eras. An era's
*off-key* commits are the ones not in its leading language. The cut with the
fewest off-key commits wins, but every extra era costs 5% of all counted
commits, so a new era must win back more than that. Each era must last at
least **2 months**, hold at least **10** counted commits, and lead with
another language than the era before it. On equal scores the cut with fewer
eras wins.

When this finds one era (you wrote one language all year), the same rule runs
on repos instead. With one era again, the slide is skipped. Eras named after
repos are hidden like any repo name: masked with `--mask-names`, left out with
`--redact`.

The card shows each era's months, all its commits, and the leading share. An
era can get one vibe; each vibe goes to the one era that shows it most, in
this order:

| Vibe | Rule |
| --- | --- |
| your busiest stretch | the most commits per month |
| after dark | the highest share of commits 22:00–04:59, at least 40% |
| the cleanup | the highest deleted ÷ added, when more lines were deleted than added |

## Archetypes

Each rule compares one value to a threshold. Rules that pass get a strength of
`value ÷ threshold`; the strongest names you, and the runner-up becomes the
"also" fact. With fewer than 10 commits you are always The Steady Builder.

| Archetype | Value | Threshold |
| --- | --- | --- |
| The Night Shipper | share of commits after 10 p.m. | 35% |
| The Early Bird | share of commits 05:00–08:59 | 30% |
| The Refactor Monk | deleted ÷ added (needs 500+ lines added) | 0.8 |
| The Weekend Warrior | share of weekend commits | 30% |
| The Streak Machine | longest streak in days | 21 |
| The Fix Whisperer | share of fix commits | 30% |
| The Polyglot | languages with at least 5% of lines | 5 |
| The Repo Hopper | repos with a commit | 8 |
| The Founder | new projects | 5 |
| The Release Captain | releases | 10 |
| The Marathoner | active days | 200 |
| The Nine-to-Fiver | office-hours share × 0.9 | 75% |
| The Steady Builder | fallback | — |

These thresholds are first guesses. If your card feels wrong, open an issue
with the relevant numbers from `gitreel --json` (leave out names and
messages) so they can be tuned with real data.

## Versus

`gitreel share` writes your counts to a JSON file: name, year, commits,
active days, longest streak, lines written, active repos, peak hour, the
after-10-pm and weekend shares, top language and archetype. No repo names,
commit messages, emails or dates. `gitreel versus FILE` compares it with your
own year; both must be for the same year, or the same month or quarter.

Five numbers are contests: **commits, active days, lines written, longest
streak and repos**. The higher number wins; equal numbers are a draw. Lines
written only counts when both sides have line counts (not with `--fast`).
Peak hour, the night and weekend shares and the top language are shown
without a winner. The score is the number of contests each side won.

Names and texts from a share file are cut to one line of 40 characters, and
shares outside 0–100% are clamped.

## Team

`gitreel team` counts **every author's** non-merge commits in the scanned
repos, with the same rules as your own (deduplicated across clones, by each
commit's own time zone). Authors with the same name after `.mailmap` are one
person. Bots and coding agents are left out. Each person gets their own year
and archetype.

- **Leaderboard**: the five people with the most commits.
- **Longest streak** and **most active days**: the highest, from each
  person's own calendar.
- **Night owl**, **early bird** and **weekend warrior**: the highest share of
  commits after 22:00 (to 04:59), from 05:00 to 08:59, and on Saturday or
  Sunday. Only people with **10 commits or more** and a share of **10% or
  more** qualify.
- **The cleaner**: the most lines deleted.

Ties go to the person with more commits. The card needs at least two people.

## Soundtrack

`story.mp4` plays a quiet lo-fi song written from the numbers; the same year
always plays the same song. It uses counts only, never names or messages.
It has no drums and peaks around −8 dBFS (about −20 LUFS), so it also sits
under a song you add in your app.

| Part | Rule |
| --- | --- |
| Melody | a bell note every two beats. The melody walks through the period once, start to end, whatever the video's length; each note plays the week it lands on (the day, for a month). The pitch is a step of a two-octave pentatonic scale, ranked by the three-week average of commits so busy stretches sit high, and it moves at most two steps from the note before. A week without commits is a rest, a note that repeats the one before keeps ringing, and busier weeks are struck harder |
| Key | your peak hour: 00:00 and 12:00 are C, 01:00 and 13:00 are C♯, and so on |
| Major or minor | minor when the commit mood is stormy or at least 35% of your commits came after 10 p.m.; major otherwise |
| Tempo | 72 BPM plus 2 per commit on an average active day, up to 92 BPM |
| Chords | soft pads playing Imaj7–vi7–IVmaj7–V7 (minor: i7–VImaj7–IIImaj7–VII7), eight beats each, with a sine bass on each chord's root |

A soft echo gives it a room. The song fades in and out with the video. It is
mono AAC-LC at 32 kHz.

## Known limits

- **Squashed commits** count as one commit at the squash time. Rebased and
  cherry-picked commits keep their author date, so their times stay right.
- **Shallow clones** miss older history; gitreel warns when it finds one.
- Commits made **with an email it does not know** are missed; add them with `--email`.
- Only repos **on this machine** are scanned. Work pushed from another machine
  but never pulled here is invisible.
