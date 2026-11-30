# chuckline

**A fast powerline-style prompt for bash.** Written in Rust. It never blocks, never
breaks your shell, and you can configure it three ways: with a setup screen, with
commands, or by asking an AI agent.

![chuckline prompt styles](docs/screenshots/prompts.png)

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash
```

Then open a new terminal tab. That's it.

<details>
<summary>Manual install from a release .tar.gz</summary>

Download the file for your machine from [Releases](https://github.com/stefanskotte/chuckline/releases)
(`aarch64-apple-darwin` = Apple Silicon, `x86_64-apple-darwin` = Intel Mac, `*-linux-musl` = any Linux, including WSL), then:

```sh
mkdir -p ~/.local/bin
tar -xzf chuckline-*.tar.gz -C ~/.local/bin
~/.local/bin/chuckline install
```

macOS binaries are signed with Developer ID and notarized by Apple, so they run after a browser
download without extra steps. To verify a download yourself:
`minisign -Vm SHA256SUMS -P RWTjQoF5UavfKtiewDig+zb3wRD0nBwF7MjVl+T1TxwrwEC8jT3D7JL1`, then
`shasum -a 256 -c SHA256SUMS --ignore-missing`.

</details>

**Updating:** `chuckline update`. chuckline checks for new versions once a day in the
background and shows a small notice in the prompt when one is available. Set
`chuckline config set update.auto_install true` to update automatically.

Works on **macOS**, **Linux** and **Windows via WSL** with bash 4.4 or newer. On macOS, Homebrew
bash is recommended (`brew install bash`); the built-in bash 3.2 works, but without command timing.
On WSL, run the same one-liner inside your Linux distro (e.g. Ubuntu); for the powerline arrows,
pick a Nerd Font in Windows Terminal under Settings → your profile → Appearance → Font face.

---

## Why chuckline

| Problem with other prompts | What chuckline does |
|---|---|
| Slow: starts Python on every prompt | One small Rust binary, about 2 ms plus git |
| Freezes in big git repos | Git runs in parallel with a 40 ms limit. If it's slower, you see the last known state while it refreshes in the background |
| Prints errors into your shell | If anything fails, you silently get your old prompt back |
| Hard to customize | Setup screen, validated commands, or just ask an AI agent |
| Breaks when other tools edit `.bashrc` | `chuckline repair` fixes it, and the prompt warns you when it's needed |

---

## Make it yours

### 1. The setup screen

```sh
chuckline configure
```

Pick segments, themes, glyphs and colors with a live preview at the bottom.

![Segments tab](docs/screenshots/tui-segments.png)

<details>
<summary>More screens: Look and Colors</summary>

![Look tab](docs/screenshots/tui-look-theme.png)
![Colors tab](docs/screenshots/tui-colors.png)

</details>

### 2. Ask an AI agent

Tell Claude (or any coding agent) what you want:

> "Make my prompt two-line with the nord theme and show the time."

The agent runs `chuckline agent-guide` to learn the commands. Every change is checked
first, and bad values are refused, so an agent can't break your setup.
For Claude Code, run `chuckline install-skill` once.

### 3. Commands

```sh
chuckline theme set nord                   # change theme
chuckline config set newline true          # two-line prompt
chuckline config set cwd.style fish        # ~/p/chuckline instead of ~/projects/chuckline
chuckline segment add time --before status # show a clock
chuckline color git_dirty - 208            # recolor one thing
chuckline preview                          # see the result
```

Or edit `~/.config/chuckline/config.toml` directly.

---

## Fonts

| Style | Font needed |
|---|---|
| `flat` (default) | **Any font** |
| `ascii` | Any font, even without UTF-8 |
| `powerline`, `round`, `slant` | A Nerd Font, e.g. `brew install --cask font-meslo-lg-nerd-font` |

Switch with `chuckline config set glyphs powerline`. If you see boxes, go back to `flat`.

---

## Themes

**Built in:** `default` · `nord` · `gruvbox` · `dracula` · `solarized` · `catppuccin` · `mono` · `basic16`

`basic16` uses your terminal's own colors, so it matches any color scheme.
Truecolor themes are adjusted automatically for terminals with fewer colors (like Terminal.app).

**Import themes from other prompts:**

```sh
chuckline theme import omp:agnoster --layout   # any oh-my-posh theme
chuckline theme import psh:solarized_dark      # any powerline-shell theme
```

Colors, separator style and (with `--layout`) segment order carry over.

---

## Segments

| Segment | Shows |
|---|---|
| `cwd` | Current directory |
| `git` | Branch, ahead/behind, staged/modified/untracked, stash |
| `status` | Exit code of the last command (only when it failed) |
| `duration` | How long the last command took (if over 2 s) |
| `jobs` | Number of background jobs |
| `venv` | Python virtualenv or conda env |
| `user`, `host` | Only when relevant (root, ssh) |
| `readonly` | Lock when you can't write to the directory |
| `aws`, `kube`, `time` | Off by default |

**Add your own:** any shell command, cached, and it never slows the prompt down:

```sh
chuckline custom add node --command 'node --version' --when-file package.json --ttl 300
```

---

## When something goes wrong

```sh
chuckline doctor   # tells you what's wrong
chuckline repair   # fixes it (backs up every file it changes)
```

**Shell won't start at all?** Run the repair from any other shell or app:

```sh
curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash -s -- --repair
```

| Need to… | Run |
|---|---|
| Update | `chuckline update` |
| Turn it off for one session | `CHUCKLINE_DISABLE=1 bash` |
| Check speed | `chuckline bench` |
| Reset settings | `chuckline config reset` |
| Remove it | `chuckline uninstall` |

---

## Secure updates

`chuckline update` and the automatic updater only install a release that passes every check:

1. The checksum list is **signed** (minisign / Ed25519), and the public key is built into
   chuckline. Without the private key, nobody can make a release that chuckline will accept.
2. The signature names the exact version, so an old release can't be passed off as a new one.
3. The download must match its signed SHA-256 **before** it is unpacked.
4. The new binary must run, report the expected version, and be newer (no downgrades).

If any check fails, nothing is installed and your current version keeps working.

## Releasing (maintainers)

```sh
scripts/release.sh 0.2.0
```

That bumps the version, runs the tests and pushes. The `release` workflow then builds macOS
(arm64, x86_64) and static Linux (x86_64, arm64) binaries, signs `SHA256SUMS` with the key in
the `MINISIGN_SECRET_KEY` secret, checks the signature against `keys/release.pub`, and publishes
the release. Existing installs pick it up within a day.

## How it stays fast

<details>
<summary>Technical details</summary>

- **One process per prompt.** Bash calls the Rust binary once. The bash side forks nothing
  else: the job count comes from `${x@P}`, and command timing from `EPOCHREALTIME` in `PS0`.
- **Deadline + cache.** Slow parts (git status, custom commands) run on threads. Anything
  that misses the deadline (`timeout_ms`, default 40) uses its cached value, and a detached
  process refreshes the cache. Repos that keep timing out are served straight from cache.
- **Instant branch name.** Read directly from `.git/HEAD`, with no git process.
- **Safe.** The prompt text is passed through a variable, so a directory named
  `$(rm -rf ~)` is only text.
- **Self-healing.** If another tool replaces `PROMPT_COMMAND`, the prompt still renders
  and tells you to run `chuckline repair`.

</details>

## Build from source

```sh
git clone https://github.com/stefanskotte/chuckline && cd chuckline
./install.sh --from-source
```

MIT licensed.
