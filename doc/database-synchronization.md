# Database synchronization

The [trace repository](baseline.md#one-trace-repository-per-product) is the
database of Tracewerk. It is a plain Git repository, and Git carries it
between colleagues, CI and the server. The [intermediate format](intermediate-format.md)
defines what is in the files. This page defines how the files get into Git and
how the work of several people comes together.

The short version: **Tracewerk does all Git work itself.** Nobody runs
`git add`, `git commit`, `git pull` or `git push` in a trace repository. Every
command that changes something commits it and synchronizes with the server,
and Tracewerk merges the work of colleagues by the meaning of the data, not
line by line.

![Anna and Ben work on the same trace repository. Tracewerk commits, fetches, merges and pushes at every step, also after Ben was offline and when both changed the same setting.](images/sync-story.svg)

## The rules at a glance

| Topic | Rule |
|---|---|
| Who runs Git | Tracewerk, through the installed `git` program |
| Commits | One per command, one per source when importing |
| Synchronization | Before and after every command that changes something |
| Reading commands | Fetch and warn, never change the working copy |
| Imported data | The newer state of the source wins as a whole |
| Reviews | Only appended, so they always merge |
| `tracewerk.toml` | Merged key by key, Tracewerk asks only if both sides changed the same key |
| Baselines | Never change, a name exists once |
| Branches | Only `main`, baselines are tags |
| Foreign content | Commands that change something stop until it is gone |
| History | Linear, never rewritten, never force pushed |

## Create and join

`tracewerk init` turns an empty directory or an empty Git repository into a
trace repository. Usually the repository already exists on the server and has
been cloned:

```console
$ gh repo create shop-trace --private --clone
$ cd shop-trace
$ tracewerk init --product shop
created tracewerk.toml, .gitignore, trace/, baselines/, reviews.jsonl
committed  init: product shop
pushed     origin/main
```

Tracewerk pushes to `origin`. If no `origin` is set, it still commits locally
and says what is missing:

```console
$ tracewerk init --product shop
committed  init: product shop
warning: No origin configured. Create a repository on your Git server and run
         git remote add origin <url>
```

This is the only Git command a user ever types. The next command that changes
something pushes everything that waited.

`tracewerk init` refuses a repository that already holds commits of anything
else. A trace repository holds trace data and nothing more.

Colleagues join with `tracewerk clone`:

```console
$ tracewerk clone https://git.example.com/bakery/shop-trace.git
cloned     shop-trace, product shop
checked    tracewerk.toml valid, only trace data
```

A plain `git clone` works too, but `tracewerk clone` checks the repository
right away.

## One commit per change

Every command that changes the trace repository ends with a commit:

| Command | Commits |
|---|---|
| `tracewerk init` | One commit |
| `tracewerk import` | One commit per source that changed, none if nothing changed |
| `tracewerk review` | One commit for all links confirmed in that run |
| `tracewerk baseline create` | One commit and one tag |
| `tracewerk repair` | One commit |
| A changed `tracewerk.toml` | One commit at the next synchronization |

One commit per source keeps the history of each source apart:
`git log -- trace/requirements/` shows every import of the requirements and
nothing else.

Tracewerk writes the commit message. The subject names what happened, the
body counts the changes, and trailers carry the details in a form a program
can read:

```text
import(requirements): DOORS baseline 12 -> 13

3 items added, 5 changed, 1 removed. 2 links became suspect.

Tracewerk-Command: import requirements
Tracewerk-Version: 1.2.0
Tracewerk-Source: requirements
Tracewerk-Source-Revision: doors-baseline-13
```

The subject starts with one of `init`, `import(<source>)`, `review`,
`baseline`, `config` or `repair`. The author is the Git identity of the user.
The trailers also mark the commit as made by Tracewerk, which matters for
[foreign content](#only-trace-data).

Together these commits form an audit trail: who imported which state of which
source, who confirmed which link, and when.

![The history of a trace repository as git log shows it, every commit made by Tracewerk with trailers](images/sync-git-log.svg)

## When Tracewerk synchronizes

Synchronization is never a separate step that someone can forget.

- **Commands that change something** synchronize around their work. Before,
  they fetch and merge the work of colleagues, so they start from the latest
  state. After, they commit and push, so colleagues see the change at once.
- **Commands that only read**, such as `tracewerk check`, fetch and warn, but
  never change the working copy:

  ```console
  $ tracewerk check
  warning: 3 changes from colleagues not merged yet, run tracewerk sync
  2 requirements, 2 verified
  ```

  Two runs of `check` in a row must give the same result. If `check` merged
  silently, they could differ for no visible reason.
- **`tracewerk sync`** does the same without any other work: merge, commit
  what is pending, push.
- **The desktop app** fetches in the background every few minutes and when
  its window gets focus. It shows when colleagues changed something and
  merges when the user is not in the middle of an action.

![Every command that changes something takes the lock, fetches and merges, does its work, commits and pushes. Offline, the commit stays local. A refused push fetches and merges again.](images/sync-command.svg)

Without a network, Tracewerk keeps working. Commits stay local, and the next
command that reaches the server pushes them. `tracewerk check` shows how many
commits wait.

## How the work of colleagues comes together

Tracewerk does not let Git merge trace data line by line. It merges each kind
of data by what it means:

| Data | When both sides changed it | Result |
|---|---|---|
| `trace/<source>/` | Two people imported the same source | The newer state of the source wins as a whole |
| `reviews.jsonl` | Two people confirmed links | Both sets of reviews are kept |
| `tracewerk.toml` | Two people changed the configuration | Merged key by key |
| `baselines/` | Two people created a baseline | Both are kept, a name exists once |

### Imported data: the newer state wins

Each source has its own directory, so two imports conflict only when they
import the same source. An import is deterministic: the same state of a
source always gives the same bytes. Two people who import the same state
therefore produce no conflict at all.

If they imported different states, for example before and after an edit in
DOORS, the newer state wins as a whole. Lines of two imports are never mixed.
"Newer" is decided by the [`export.json`](importers.md) of the import:

1. The revision of the source, if the source system has one that can be
   ordered, such as a DOORS baseline or a Git commit.
2. Otherwise the time of the export.

The import that lost stays in the history, and the merge commit names both
states.

![Anna imported DOORS baseline 12, Ben baseline 13. The higher revision wins as a whole, baseline 12 stays in the history.](images/sync-import.svg)

### Reviews: only appended

A review confirms that one link is still correct for exactly the current
texts. `reviews.jsonl` only grows: Tracewerk appends reviews and never changes
or removes one. Merging two sides therefore means taking all reviews of both,
removing exact duplicates and writing them in canonical order. This always
works, without any question to the user. If two people confirm the same link,
both reviews are kept, and the history shows both.

![Both sides appended reviews. Tracewerk keeps all of them, removes the exact duplicate and writes them in canonical order.](images/sync-reviews.svg)

### `tracewerk.toml`: merged key by key

Tracewerk reads both sides and their common ancestor and merges them key by
key. Changes to different keys or different sources merge without a question.
Comments and the order of the file stay as they are.

![tracewerk.toml merged key by key: keys changed on one side merge silently, a key changed differently on both sides needs a choice](images/sync-config.svg)

Only when both sides changed the same key to different values does Tracewerk
ask:

```console
$ tracewerk sync
conflict in tracewerk.toml: sources.requirements.include
  mine     ["spec/requirements.md"]
  theirs   ["spec/requirements.md", "spec/pickup.md"]
$ tracewerk sync --take theirs sources.requirements.include
merged     tracewerk.toml
pushed     origin/main
```

The desktop app shows the same choice in a dialog. Until the question is
answered, the own commits stay local. All other commands keep working, they
only do not push.

### Baselines: never changed

A baseline never changes after it is created, and its name exists once. Two
baselines with different names merge without a question. If two people
created a baseline with the same name at the same time, the one that reaches
the server second is refused. Its creator picks a new name and creates it
again.

### A history that reads like a protocol

The history stays linear. Before pushing, Tracewerk puts its own commits that
are not pushed yet on top of the state of the server and applies the rules
above again. If the server refuses a push because a colleague was faster,
Tracewerk fetches, merges and tries again. It never forces a push and never
changes a commit that was already pushed, so no work of a colleague can get
lost.

## Only trace data

The trace repository holds trace data and nothing else. Tracewerk knows every
path that may exist in it (see the
[layout](baseline.md#layout-of-the-trace-repository)) and checks the repository
before every command:

| Found | Commands that change something | `tracewerk check` |
|---|---|---|
| A foreign file, for example `notes.txt` | Stop and list it | Reports it as an error |
| A file Tracewerk writes, edited by hand | Stop and list it | Reports it as an error |
| `tracewerk.toml`, edited by hand | Validate it and commit it as `config` | Validates it |
| A commit without Tracewerk trailers, only `tracewerk.toml` | Continue | Warns |
| A commit without Tracewerk trailers, other files | Stop | Reports it as an error |

![The trace repository tree with a hand-edited tracewerk.toml, a hand-edited items file and a foreign notes.txt, and what Tracewerk does with each](images/sync-foreign.svg)

```console
$ tracewerk import
error: the trace repository holds content Tracewerk did not write
  notes.txt                            foreign file, remove it
  trace/requirements/items.jsonl       edited by hand, run tracewerk repair
```

`tracewerk repair` restores every file that Tracewerk writes and commits the
result. It never deletes a file that Tracewerk did not write. A foreign file
is removed by the user, because only the user knows whether it is still
needed somewhere else.

Hand edits of generated files are refused because they would break hashes and
baselines. `tracewerk.toml` is the one file meant to be edited by hand.

## Safe when interrupted

Two Tracewerk processes can work on the same repository, for example the
desktop app and a command in a terminal. An action can also be interrupted by
a crash, by Ctrl+C or by a lost network. Three rules keep the repository
consistent:

1. **One writer at a time.** Every command that changes something holds a
   lock file in `.git/`, where it is never committed. A second process waits a
   few seconds and then stops with "Another Tracewerk process is working on
   this repository". Reading commands need no lock. The desktop app pauses its
   background fetch while the lock is held.
2. **Commit locally first.** A command commits its work before it touches the
   network. An interruption can lose a synchronization, never the work itself.
3. **Clean up on the next start.** If Tracewerk finds a rebase that was
   interrupted, or a lock whose process is gone, it aborts the rebase, frees
   the lock and synchronizes again from the start. Every step can be repeated
   safely, so this always ends in the same state.

![A crash during the rebase loses no work. The next start aborts the rebase, frees the lock and synchronizes again.](images/sync-interrupted.svg)

The user never has to run `git rebase --abort` or remove a lock by hand.

## Git under the hood

Tracewerk runs the installed `git` program as a separate process. Everything
the user set up for Git therefore works for Tracewerk too: SSH keys,
credential helpers, the company proxy and the Git identity. Tracewerk needs
Git 2.40 or later.

Tracewerk uses only these Git commands: `init`, `clone`, `status`, `add`,
`commit`, `fetch`, `rebase`, `push`, `tag`, `log`, `rev-parse`, `ls-files`
and `cat-file`. It turns off the user's Git hooks for its own calls, so that
local scripts cannot change what it does.

## Branches and baselines

A trace repository has one branch, `main`. Every colleague and every CI job
works on it, and Tracewerk always pushes to it. A baseline is an annotated Git
tag with the name of the baseline. `tracewerk baseline create` writes the
baseline, commits it, tags the commit and pushes both. `tracewerk check`
reports branches other than `main` on the server.

## Open questions

- **Maintenance of older releases.** Safety projects often maintain release
  1.x while 2.0 is being built. That would need one branch per maintained
  release, a way to say which release a command works on, and a rule for
  reviews that apply to several releases. One `main` comes first. Maintenance
  branches follow when a project needs them.

## Design decisions

| Question | Decision | Reason |
|---|---|---|
| Who commits and pushes? | Tracewerk, after every command that changes something. | A forgotten commit or push hides work from colleagues. Early sharing keeps conflicts small. |
| Who pulls? | Tracewerk, before every command that changes something. | Starting from an old state is the main source of conflicts. |
| Should `check` merge? | No. It fetches and warns. | Two runs in a row must give the same result. |
| Let Git merge trace data? | No. Tracewerk merges each kind of data by its meaning. | Line merges of generated files produce data no import could have written. |
| Store reviews as current state? | No. Only append them. | Appended reviews always merge, and they are the audit trail. |
| Signed tags? | No. Plain annotated tags. | The commit hash already covers every file. Keys add setup without adding protection inside the repository. |
| Library or `git` program? | The installed `git` program. | Credentials, proxy and identity work as the user set them up. |
| One branch or several? | One, `main`. | Every colleague sees the same state. Maintenance branches are an open question. |
