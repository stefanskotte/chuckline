---
name: chuckline
description: Configure, theme, fix or speed up the user's chuckline bash prompt (powerline-style prompt). Use when the user asks to change how their shell prompt looks or behaves, add or remove prompt segments, import a powerline or oh-my-posh theme, or repair a broken bash prompt.
---

# chuckline prompt configuration

Run `chuckline agent-guide` first. It prints the full, version-matched command reference.

How to work:
1. Inspect with `chuckline config show`, `chuckline segments`, `chuckline themes`.
2. Change things only through `chuckline config set`, `segment`, `theme`, `color` and `custom`.
   These commands validate the change and refuse bad values without writing anything.
3. Run `chuckline preview` (also with `--status 1 --jobs 1 --duration 5000`) and show the user the result.
4. For a broken shell, run `chuckline doctor` and then `chuckline repair`. Repair backs up the files it changes.

Never add chuckline lines to ~/.bashrc by hand.
