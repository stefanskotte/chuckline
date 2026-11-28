# chuckline — guide for AI agents

You are configuring **chuckline**, a powerline-style bash prompt. Every setting can
be changed with a CLI command that **validates the change and refuses bad values**,
so prefer these commands over editing the file by hand. Changes take effect at the
user's next prompt. No restart is needed.

## Ground rules

1. Look before you change anything: `chuckline config show`, `chuckline segments`,
   `chuckline themes`, `chuckline roles` (each has `--json`).
2. Make the change with the commands below. A non-zero exit means it was refused,
   and the message says why. Nothing is written in that case.
3. Check the result with `chuckline preview` (add `--status 1 --jobs 2 --duration 5000`
   to see the error, jobs and timing segments). Show the user the output.
4. If the user's shell itself is broken, run `chuckline doctor`, then `chuckline repair`.
   Repair backs up every file it touches into `~/.config/chuckline/backups/`.
5. Don't put chuckline lines in `~/.bashrc` yourself. The managed block is enough,
   and `chuckline repair` keeps it at the end of the file.

## Commands

| Goal | Command |
|---|---|
| Show effective config | `chuckline config show [--json]` |
| Read one key | `chuckline config get cwd.max_depth` |
| Set a key | `chuckline config set <key> <value>` (TOML syntax: `true`, `3`, `"text"`, `["a","b"]`) |
| Remove an override | `chuckline config unset <key>` |
| Pick a theme | `chuckline theme set nord` |
| Import a theme | `chuckline theme import omp:agnoster` (oh-my-posh), `psh:solarized_dark` (powerline-shell), a URL or a file. Add `--layout` to also copy its segment order |
| Recolor one thing | `chuckline color cwd "#ffffff" "#005f87"`, `chuckline color git_dirty - 208` (`-` keeps the current value), `chuckline color cwd reset` |
| Enable a segment | `chuckline segment add time --before status` |
| Disable a segment | `chuckline segment remove host` |
| Reorder | `chuckline segment move git 1` (0-based index) |
| Custom segment | `chuckline custom add node --command 'node --version' --when-file package.json --ttl 300 --bg 22 --fg 15` |
| Remove custom | `chuckline custom remove node` |
| Preview | `chuckline preview [--theme T] [--glyphs G] [--width 80]` |
| Health check | `chuckline doctor` / `chuckline repair` |
| Speed check | `chuckline bench` |
| Update | `chuckline update` (`--check` only reports; `--from-source` builds from git) |

## Keys

- `theme` (string): builtin `default basic16 nord gruvbox dracula solarized catppuccin mono`,
  or a user theme in `~/.config/chuckline/themes/<name>.toml`.
- `glyphs`: `powerline` | `round` | `slant` need a patched or Nerd Font. `flat` (colored blocks,
  plain unicode) and `ascii` work with any font. If the user reports boxes or `?` marks,
  set `glyphs flat`. To get the arrows: `brew install --cask font-meslo-lg-nerd-font`,
  then select that font in the terminal's settings.
- `color_depth`: `auto` | `truecolor` | `256` | `16`. macOS Terminal.app: use `256`.
- `segments` (array, in order): `user host cwd readonly git venv aws kube jobs duration time status`
  plus `custom:<name>`.
- `newline` (bool): two-line prompt. `prompt_char` (string, e.g. `"❯"` or `"$"`).
- `timeout_ms` (int, default 40): the most the prompt waits for slow work (git status,
  custom commands). Anything slower is served from cache and refreshed in the background.
  Don't raise it to "fix" a slow repo; the cache already handles that.
- `max_width_pct` (int): when the prompt is too wide, the path shrinks first, then
  low-priority segments are dropped.
- `cwd.style` `full|fish|basename`, `cwd.max_depth`, `cwd.home_symbol`, `cwd.thin_separators`.
- `user.show` / `host.show`: `auto|always|never`; `user.default_user`.
- `git.status` (false = branch only, zero subprocesses), `git.untracked`, `git.counts`,
  `git.stash`, `git.stale_marker`.
- `status.show_ok`, `status.pipestatus`, `status.signal_names`; `duration.min_ms`; `time.format`
  (`%H %M %S %I %p %d %m %Y %y`).
- `update.check` (bool, default true): look for a new release once a day in the background.
  `update.auto_install` (bool, default false): install it automatically.
- `icons.<segment>`: replace an icon or prefix, e.g. `chuckline config set icons.venv "🐍"`,
  `icons.git ""`.
- `colors.<role>.fg|bg|bold`: per-role overrides. Run `chuckline roles` for the list. Colors are
  names (`red`, `bright_blue`), 0-255, or `#rrggbb`. They are downsampled automatically
  on 256- and 16-color terminals.

## Custom segments

```toml
[[custom]]
name = "node"
command = "node --version"     # /bin/sh -c, run in $PWD, first stdout line shown
when_file = ["package.json"]   # optional: only in dirs containing one of these
when_env = []                  # optional: only when one of these env vars is set
ttl_secs = 300                 # cache per directory; 0 = run every prompt
timeout_ms = 40                # optional, defaults to the global timeout_ms
fg = "15"
bg = "#215732"
```
Custom commands never block the prompt. A slow one shows its last cached value.
Keep commands cheap, and set `ttl_secs` for anything that doesn't change every prompt.

## Typical requests → commands

- "Two lines with an arrow": `config set newline true` then `config set prompt_char "❯"`
- "Shorter path": `config set cwd.style fish` or `config set cwd.max_depth 2`
- "Always show user@host": `config set user.show always` then `config set host.show always`
- "Show the time": `segment add time --before status`
- "Something like agnoster": `theme import omp:agnoster --layout`
- "It looks broken / boxes": `config set glyphs flat`
- "Prompt is slow": `chuckline bench`. If git is the cause: `config set git.untracked false`
- "Undo everything": `chuckline config reset` (backs up the old file)
