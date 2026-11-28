c=chuckline
row(){ printf '\033[38;5;245m  %s\033[0m\n  ' "$1"; shift; $c preview "$@" | tr -d '\n'; printf '\033[0mgit push\n\n'; }
echo
row "powerline · nord · last command failed after 4.3s, 1 background job" --theme nord --glyphs powerline --status 1 --jobs 1 --duration 4300
row "round · catppuccin" --theme catppuccin --glyphs round
row "slant · gruvbox · last command exited with 1" --theme gruvbox --glyphs slant --status 1
row "flat · dracula · works with any font" --theme dracula --glyphs flat --duration 2600
row "ascii · basic16 · follows your terminal palette" --theme basic16 --glyphs ascii --status 130
