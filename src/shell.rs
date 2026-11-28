//! Bash integration: the init script and the managed ~/.bashrc block.
use std::path::{Path, PathBuf};

pub const INIT_VERSION: u32 = 1;
pub const BEGIN: &str = "# >>> chuckline >>>";
pub const END: &str = "# <<< chuckline <<<";

const INIT: &str = r#"# chuckline bash integration — generated, do not edit.
# Regenerate with `chuckline repair`.  Disable for one shell: CHUCKLINE_DISABLE=1 bash
# chuckline-init-version: @VERSION@
[ -n "${BASH_VERSION-}" ] || return 0
case $- in *i*) ;; *) return 0 ;; esac
[ "${CHUCKLINE_DISABLE-}" = 1 ] && return 0

__chuckline_bin='@BIN@'
if [ ! -x "$__chuckline_bin" ]; then
  __chuckline_bin=$(type -P chuckline 2>/dev/null) || return 0
fi

# Make the `chuckline` command available (string test, no fork).
case ":$PATH:" in *":${__chuckline_bin%/*}:"*) ;; *) PATH="${__chuckline_bin%/*}:$PATH" ;; esac

# The prompt the user had before chuckline: used if the binary ever fails.
: "${__chuckline_orig_ps1=$PS1}"
__chuckline_status=0
__chuckline_pipestatus=0
__chuckline_t0=
__chuckline_j=0
__chuckline_fresh=0
__chuckline_ab=('' 1)

# Runs FIRST in PROMPT_COMMAND: grab $?/PIPESTATUS, then hand $? on unchanged.
__chuckline_capture() {
  __chuckline_status=$? __chuckline_pipestatus="${PIPESTATUS[*]}"
  # bash-preexec (iTerm2, Atuin, ...) may run before us and clobber $?; it saves it.
  if [[ -n ${__bp_last_ret_value-} && ${PROMPT_COMMAND%%__chuckline_capture*} == *__bp_precmd_invoke_cmd* ]]; then
    __chuckline_status=$__bp_last_ret_value
    __chuckline_pipestatus=${BP_PIPESTATUS[*]:-$__bp_last_ret_value}
  fi
  return "$__chuckline_status"
}

# Job count without forking (bash >= 4.4 expands \j via ${x@P}).
if (( BASH_VERSINFO[0] > 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 4) )); then
  eval '__chuckline_jobs() { __chuckline_j="\j"; __chuckline_j=${__chuckline_j@P}; }'
else
  __chuckline_jobs() { __chuckline_j=$(jobs -p | wc -l); __chuckline_j=${__chuckline_j//[!0-9]/}; }
fi

# PS1 shows a variable, so nothing in the prompt text (e.g. a directory named
# '$(rm -rf ~)') is ever expanded. If PROMPT_COMMAND loses our hook, the
# fallback branch renders anyway (one fork) and shows a "run chuckline repair" hint.
# __chuckline_ab[1] holds the rendered prompt; [0] is always empty.
__chuckline_ps1_tpl='${__chuckline_ab[__chuckline_fresh]:-$(__chuckline_heal)}${__chuckline_ab:$((__chuckline_fresh=0)):0}'

# Bash sometimes redraws the prompt without running PROMPT_COMMAND (e.g. after a
# failed history expansion), so only warn when the hooks are really gone.
__chuckline_heal() {
  local __w=--unhooked
  [[ " ${PROMPT_COMMAND[*]-} " == *__chuckline_precmd* ]] && __w=
  "$__chuckline_bin" prompt $__w --columns "${COLUMNS:-0}" 2>/dev/null || printf '%s' '$ '
}

# Runs LAST in PROMPT_COMMAND, after other tools (direnv, conda, ...) changed env.
__chuckline_precmd() {
  local __d=0 __out
  if [[ -n $__chuckline_t0 && -n ${EPOCHREALTIME-} ]]; then
    __d=${EPOCHREALTIME/[.,]/}
    __d=$(( (__d - __chuckline_t0) / 1000 ))
  fi
  __chuckline_t0=
  __chuckline_jobs
  __out=$("$__chuckline_bin" prompt --status "$__chuckline_status" --pipestatus "$__chuckline_pipestatus" \
    --jobs "${__chuckline_j:-0}" --duration "$__d" --columns "${COLUMNS:-0}" 2>/dev/null)
  if [[ -n $__out ]]; then
    __chuckline_ab[1]=$__out
    __chuckline_fresh=1
    PS1=$__chuckline_ps1_tpl
  else
    PS1=$__chuckline_orig_ps1
  fi
  return "$__chuckline_status"
}

# Command timing: PS0 is expanded right before a command runs. The arithmetic
# inside the substring offset stores the start time without forking.
if [[ -n ${EPOCHREALTIME-} ]]; then
  __chuckline_ps0='${__chuckline_ab:$((__chuckline_t0=${EPOCHREALTIME/[.,]/},0)):0}'
  PS0=${PS0-}
  PS0=${PS0//"$__chuckline_ps0"/}
  PS0=$__chuckline_ps0$PS0
fi

__chuckline_install() {
  local __c __l __out=
  if (( BASH_VERSINFO[0] >= 5 )) && [[ ${PROMPT_COMMAND@a} == *a* ]]; then
    local -a __pc=() __tail=()
    for __c in "${PROMPT_COMMAND[@]}"; do
      [[ $__c == __chuckline_capture || $__c == __chuckline_precmd || -z $__c ]] && continue
      if [[ $__c == *__bp_interactive_mode* ]]; then __tail+=("$__c"); else __pc+=("$__c"); fi
    done
    PROMPT_COMMAND=(__chuckline_capture "${__pc[@]}" __chuckline_precmd "${__tail[@]}")
    return
  fi
  # String form. Remove our hooks, then tidy each line so no stray ';' is left
  # behind (a line starting with ';' is a syntax error).
  __c=${PROMPT_COMMAND-}
  __c=${__c//__chuckline_capture/}
  __c=${__c//__chuckline_precmd/}
  while IFS= read -r __l; do
    while [[ $__l == *\;[[:space:]]\;* ]]; do __l=${__l/;[[:space:]];/;}; done
    while [[ $__l == [\;[:space:]]* ]]; do __l=${__l:1}; done
    while [[ $__l == *[\;[:space:]] ]]; do __l=${__l%?}; done
    # bash-preexec's one-shot installer sometimes survives its own cleanup
    [[ $__l == __bp_install && $__c == *__bp_precmd_invoke_cmd* ]] && continue
    [[ -n $__l ]] && __out+=$__l$'\n'
  done <<< "$__c"
  __out=${__out%$'\n'}
  # bash-preexec must stay last: render before its __bp_interactive_mode.
  if [[ $__out == *__bp_interactive_mode* ]]; then
    __out=${__out/__bp_interactive_mode/__chuckline_precmd$'\n'__bp_interactive_mode}
    PROMPT_COMMAND=__chuckline_capture$'\n'$__out
  else
    PROMPT_COMMAND=__chuckline_capture$'\n'${__out:+$__out$'\n'}__chuckline_precmd
  fi
}
__chuckline_install

# `chuckline doctor|repair` get the live shell state; repair re-sources this file.
chuckline() {
  case ${1-} in
    doctor|repair|install)
      CHUCKLINE_LIVE=1 \
      CHUCKLINE_LIVE_PC="$(declare -p PROMPT_COMMAND 2>/dev/null)" \
      CHUCKLINE_LIVE_PS1="$PS1" \
      CHUCKLINE_LIVE_BASH="$BASH_VERSION" \
      CHUCKLINE_LIVE_PROMPTVARS="$(shopt -q promptvars && echo on || echo off)" \
      CHUCKLINE_LIVE_INIT="${BASH_SOURCE[0]}" \
        command "$__chuckline_bin" "$@"
      local __rc=$?
      if [[ ${1-} != doctor && -r '@INIT@' ]]; then . '@INIT@'; fi
      return $__rc ;;
    *) command "$__chuckline_bin" "$@" ;;
  esac
}
"#;

pub fn init_path() -> PathBuf {
    crate::util::config_dir().join("init.bash")
}

pub fn init_script() -> String {
    let bin = crate::util::bin_path().to_string_lossy().replace('\'', "'\\''");
    let init = init_path().to_string_lossy().replace('\'', "'\\''");
    INIT.replace("@BIN@", &bin).replace("@INIT@", &init).replace("@VERSION@", &INIT_VERSION.to_string())
}

pub fn write_init() -> std::io::Result<PathBuf> {
    let p = init_path();
    crate::util::atomic_write(&p, init_script().as_bytes())?;
    Ok(p)
}

pub fn block() -> String {
    let p = init_path();
    let home = crate::util::home();
    let shown = match p.strip_prefix(&home) {
        Ok(rel) => format!("$HOME/{}", rel.display()),
        Err(_) => p.display().to_string(),
    };
    format!(
        "{BEGIN}\n# Managed by chuckline. `chuckline repair` rewrites this block; keep it at the end of the file.\n\
         [ -r \"{shown}\" ] && . \"{shown}\"\n{END}\n"
    )
}

pub const LOGIN_BEGIN: &str = "# >>> chuckline login >>>";
pub const LOGIN_END: &str = "# <<< chuckline login <<<";

pub fn login_block() -> String {
    format!(
        "{LOGIN_BEGIN}\n# macOS terminals start login shells, which skip ~/.bashrc. Load it.\n\
         [ -r \"$HOME/.bashrc\" ] && . \"$HOME/.bashrc\"\n{LOGIN_END}\n"
    )
}

/// Remove every managed block delimited by begin/end; returns (text, count removed).
pub fn strip_blocks(text: &str, begin: &str, end: &str) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    let mut n = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t == begin {
            inside = true;
            n += 1;
            continue;
        }
        if inside {
            if t == end {
                inside = false;
            }
            continue;
        }
        out.push_str(line);
    }
    (out, n)
}

/// Lines outside our blocks that look like they would fight with chuckline.
pub fn conflicting_lines(text: &str) -> Vec<(usize, String)> {
    let (_, _) = (0, 0);
    let mut v = Vec::new();
    let mut inside = false;
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t == BEGIN {
            inside = true;
        }
        if t == END {
            inside = false;
            continue;
        }
        if inside || t.starts_with('#') {
            continue;
        }
        let hits = [
            "PROMPT_COMMAND=", "PS1=", "powerline", "starship init", "oh-my-posh", "liquidprompt",
            "bash-git-prompt", "gitprompt.sh", "chuckline init",
        ];
        if hits.iter().any(|h| t.contains(h)) {
            v.push((i + 1, line.to_string()));
        }
    }
    v
}

/// The file a macOS login bash reads: first existing of these, else .bash_profile.
pub fn login_file(home: &Path) -> PathBuf {
    for f in [".bash_profile", ".bash_login", ".profile"] {
        let p = home.join(f);
        if p.exists() {
            return p;
        }
    }
    home.join(".bash_profile")
}

pub fn sources_bashrc(text: &str) -> bool {
    text.lines().any(|l| {
        let t = l.trim();
        !t.starts_with('#') && t.contains(".bashrc") && (t.contains(". ") || t.contains("source "))
    })
}
