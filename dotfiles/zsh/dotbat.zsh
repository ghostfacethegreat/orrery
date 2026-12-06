# .Bat zsh integration. Modular, guarded, and fast.
# Personal overrides: ~/.config/dotbat/overrides.zsh (never managed).
export PATH="$HOME/.local/bin:$PATH"

# Discover Homebrew without requiring a separate Oh My Zsh framework.
if [[ -z "${HOMEBREW_PREFIX:-}" ]]; then
  if [[ -x /opt/homebrew/bin/brew ]]; then
    export HOMEBREW_PREFIX="/opt/homebrew"
  elif [[ -x /usr/local/bin/brew ]]; then
    export HOMEBREW_PREFIX="/usr/local"
  fi
fi
# Rustup may be installed as a Homebrew keg-only formula; its toolchain shims live in ~/.cargo/bin.
export PATH="$HOME/.cargo/bin:$PATH"
if [[ -n "${HOMEBREW_PREFIX:-}" ]]; then
  export PATH="$HOMEBREW_PREFIX/opt/rustup/bin:$HOMEBREW_PREFIX/bin:$HOMEBREW_PREFIX/sbin:$PATH"
fi

# History and completion.
HISTFILE="${HISTFILE:-$HOME/.zsh_history}"
HISTSIZE=50000
SAVEHIST=50000
setopt AUTO_CD EXTENDED_HISTORY HIST_IGNORE_ALL_DUPS HIST_IGNORE_SPACE SHARE_HISTORY
unsetopt BEEP
autoload -Uz compinit
compinit -C
zstyle ':completion:*' menu select
zstyle ':completion:*' matcher-list 'm:{a-zA-Z}={A-Za-z}'

if command -v starship >/dev/null 2>&1; then eval "$(starship init zsh)"; fi
if command -v zoxide >/dev/null 2>&1; then eval "$(zoxide init zsh)"; fi
if command -v mise >/dev/null 2>&1; then eval "$(mise activate zsh)"; fi

# fzf: Ctrl-T file picker and Alt-C directory picker.
export FZF_DEFAULT_OPTS="${FZF_DEFAULT_OPTS:-} --height=70% --layout=reverse --border --info=inline --prompt='› ' --pointer='▌' --color=fg:#c9c4d4,fg+:#f5f3ff,bg:#16151c,bg+:#282533,hl:#a78bfa,hl+:#c4b5fd,prompt:#a78bfa,pointer:#c4b5fd,marker:#86efac,border:#484454"
if command -v fd >/dev/null 2>&1; then
  export FZF_DEFAULT_COMMAND='fd --type f --hidden --follow --exclude .git'
  export FZF_ALT_C_COMMAND='fd --type d --hidden --follow --exclude .git'
fi
if command -v fzf >/dev/null 2>&1; then
  if [[ -n "${HOMEBREW_PREFIX:-}" && -r "$HOMEBREW_PREFIX/opt/fzf/shell/key-bindings.zsh" ]]; then
    source "$HOMEBREW_PREFIX/opt/fzf/shell/key-bindings.zsh"
    [[ -r "$HOMEBREW_PREFIX/opt/fzf/shell/completion.zsh" ]] && source "$HOMEBREW_PREFIX/opt/fzf/shell/completion.zsh"
  elif [[ -r "$HOME/.fzf.zsh" ]]; then
    source "$HOME/.fzf.zsh"
  fi
fi
if command -v atuin >/dev/null 2>&1; then eval "$(atuin init zsh --disable-up-arrow)"; fi

# Useful, guarded aliases.
if command -v eza >/dev/null 2>&1; then
  alias ls='eza --icons=auto --group-directories-first'
  alias ll='eza -lah --icons=auto --group-directories-first'
  alias la='eza -a --icons=auto'
  alias lt='eza --tree --level=2 --icons=auto'
fi
if command -v bat >/dev/null 2>&1; then alias catp='bat --paging=never'; fi
if command -v nvim >/dev/null 2>&1; then alias v='nvim'; fi
if command -v lazygit >/dev/null 2>&1; then alias lg='lazygit'; fi
if command -v git >/dev/null 2>&1; then
  alias gs='git status --short --branch'
  alias gl='git log --graph --decorate --oneline -20'
  alias gd='git diff'
fi
alias c='clear'
alias ..='cd ..'
alias ...='cd ../..'
mkcd() { [[ -n "$1" ]] || return 2; mkdir -p -- "$1" && cd -- "$1"; }

# Pick a saved tmux session by name.
if command -v sesh >/dev/null 2>&1 && command -v jq >/dev/null 2>&1 && command -v fzf >/dev/null 2>&1; then
  s() {
    local selected
    selected="$(sesh list --json 2>/dev/null | jq -r '.[].name' | fzf)"
    [[ -n "$selected" ]] && sesh connect "$selected"
  }
fi

alias o='dotbat'
alias od='dotbat doctor'
alias oi='dotbat install'
alias oa='dotbat apps'
alias op='dotbat projects'
alias oo='dotbat open'
alias oconfig='dotbat config --show'
alias octl='dotbat'
alias miyori='dotbat open miyori-ai'

# Work, school, and personal directories stay separate.
_dotbat_workspace() {
  local name="$1"
  local root="${DOTBAT_PROJECTS_HOME:-$HOME/Projects}"
  local directory="$root/$name"
  [[ -n "$name" ]] || return 2
  mkdir -p "$directory" || return 1
  if command -v tmux >/dev/null 2>&1; then
    if [[ -n "${TMUX:-}" ]]; then
      tmux new-window -n "$name" -c "$directory"
    else
      tmux new-session -A -s "dotbat-$name" -c "$directory"
    fi
  else
    cd "$directory"
  fi
}
bw() { _dotbat_workspace Work }
bs() { _dotbat_workspace School }
bp() { _dotbat_workspace Personal }
alias t='tmux'
alias ta='tmux attach -t'
alias tn='tmux new-session -s'

bindkey -v
bindkey '^P' up-history
bindkey '^N' down-history
bindkey '^?' backward-delete-char
bindkey '^w' backward-kill-word
bindkey '\e[3~' delete-char

# Suggestions, personal overrides, then syntax highlighting (must be last).
if [[ -n "${HOMEBREW_PREFIX:-}" ]]; then
  [[ -r "$HOMEBREW_PREFIX/share/zsh-autosuggestions/zsh-autosuggestions.zsh" ]] && source "$HOMEBREW_PREFIX/share/zsh-autosuggestions/zsh-autosuggestions.zsh"
fi
[[ -f "$HOME/.config/dotbat/overrides.zsh" ]] && source "$HOME/.config/dotbat/overrides.zsh"
if [[ -n "${HOMEBREW_PREFIX:-}" ]]; then
  [[ -r "$HOMEBREW_PREFIX/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh" ]] && source "$HOMEBREW_PREFIX/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh"
fi

# .Bat startup banner (procedural ASCII artwork + system info), shown once
# per interactive session on a TTY. The binary honours [appearance] settings
# (banner/system_info/banner_color/banner_seed) and NO_COLOR, and prints
# nothing when disabled or misconfigured — safe for shell startup.
# Opt out per-session with DOTBAT_NO_BANNER=1.
if [[ -o interactive && -t 1 && -z "${DOTBAT_BANNER_SHOWN:-}" && -z "${DOTBAT_NO_BANNER:-}" && -z "${CI:-}" ]]; then
  export DOTBAT_BANNER_SHOWN=1
  if command -v dotbat >/dev/null 2>&1; then
    # banner/system are Rust-CLI commands; suppress errors so a Python
    # fallback install (or broken config) can never break shell startup.
    dotbat banner 2>/dev/null || true
  elif [[ "${DOTBAT_WELCOME:-${ORRERY_WELCOME:-1}}" = "1" ]]; then
    printf '\033[38;2;139;124;246m◆\033[0m \033[38;2;196;181;253m.Bat\033[0m · \033[38;2;107;104;128mtype "dotbat" for commands\033[0m\n'
  fi
fi
