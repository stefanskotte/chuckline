# chuckline

A powerline-style prompt for **bash**, written in Rust, built so your prompt feels like it was never modified.

```
 ~/Devel/chuckline  ⎇ main ✚2 …1  ✦ 1  2.3s  ✘ 1 
```

```sh
curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash
```

## Why another one

Most powerline prompts for bash are Python scripts that start an interpreter on every prompt,
print tracebacks into your shell and freeze on large git repos. chuckline is built to avoid that:

- **One fast process per prompt.** A single Rust binary renders in about 2 ms plus git. The
  bash side forks nothing else: the job count comes from `${x@P}` and command timing from
  `EPOCHREALTIME` in `PS0`.
- **Never blocks.** Slow work (git status, custom commands) runs on threads under a hard
  deadline (`timeout_ms`, default 40). Anything that misses it shows its last cached value, and a
  detached process refreshes the cache. Repos that keep timing out are marked slow and served from
  cache immediately, so huge monorepos stay instant. The branch name is always live, read
  straight from `.git/HEAD`.
- **Never breaks your shell.** If the binary fails, you get your old `PS1` back, not an error.
  The prompt text is passed via a variable, so a directory named `$(rm -rf ~)` is just text.
- **Heals itself.** If another tool overwrites `PROMPT_COMMAND`, the prompt keeps rendering and
  tells you to run `chuckline repair`.

## Make it yours: three ways

1. **Setup screen:** `chuckline configure` opens a full-screen configurator (segments,
   theme, glyphs, per-role colors, behaviour) with a live preview.
2. **Ask an AI agent:** "make my prompt two-line with the nord theme and show the time".
   Agents run `chuckline agent-guide` to learn the commands. Each change is validated and bad
   values are refused, so an agent can't break your config. `chuckline install-skill` adds a
   Claude Code skill.
3. **Commands / file:** `chuckline config set cwd.style fish`, `chuckline segment add time`,
   `chuckline color git_dirty - 208`, or edit `~/.config/chuckline/config.toml`.

## Fonts

| `glyphs` | Needs |
|---|---|
| `flat` (default) | any font: colored blocks with plain unicode symbols |
| `ascii` | any font, any locale |
| `powerline`, `round`, `slant` | a patched / Nerd Font, e.g. `brew install --cask font-meslo-lg-nerd-font` |

`chuckline doctor` prints a glyph test line.

## Themes

Built in: `default basic16 nord gruvbox dracula solarized catppuccin mono`. `basic16` uses only
the 16 ANSI colors, so it follows your terminal's color scheme. Truecolor themes are downsampled
automatically for 256- and 16-color terminals (e.g. Terminal.app).

Import from other prompts:

```sh
chuckline theme import omp:agnoster --layout     # any oh-my-posh theme (JSON/TOML)
chuckline theme import psh:solarized_dark        # any powerline-shell theme
chuckline theme import https://…/my.omp.json
```

The import carries over colors (including git-dirty and error colors from oh-my-posh templates),
the separator style and, with `--layout`, the segment order. Language segments (node, go, ruby,
rust…) become cached custom segments. Go-template logic and right-aligned blocks don't map to
bash, and the importer says what it skipped.

## Segments

`user host cwd readonly git venv aws kube jobs duration time status`, plus custom ones:

```sh
chuckline custom add node --command 'node --version' --when-file package.json --ttl 300 --bg 22
```

## Repair

```sh
chuckline doctor     # checks ~/.bashrc, login file, hooks, PATH, locale, config, speed
chuckline repair     # fixes it all; every edited file is backed up to ~/.config/chuckline/backups
```

`repair` puts the managed block back at the end of `~/.bashrc` (installers like to append after
it), makes sure `~/.bash_profile` loads `~/.bashrc` (macOS terminals start login shells), regenerates
the init script and resets an unparseable config (keeping a backup). If your shell won't even
start, run it from any other shell:

```sh
curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash -s -- --repair
```

Disable for one session: `CHUCKLINE_DISABLE=1 bash`. Remove: `chuckline uninstall`.

## Requirements

macOS or Linux, bash ≥ 4.4 (Homebrew bash recommended; command timing needs bash ≥ 5).
The macOS system `/bin/bash` 3.2 works, but without timing.

## Build

```sh
cargo build --release && ./install.sh --from-source
```

MIT licensed.
