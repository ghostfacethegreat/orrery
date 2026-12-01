# Orrery zsh integration. Keep this file terminal-first and fast.
# Personal overrides: ~/.config/orrery/overrides.zsh (never managed).

export ORRERY_VIOLATE=${ORRERY_VIOLATE:-1}

# Completion system (only initialise once).
if [ -z "${__orrery_compinit:-}" ]; then
  autoload -Uz compinit
  compinit -C
  __orrery_compinit=1
fi

zstyle ':completion:*' menu select
zstyle ':completion:*' matcher-list 'm:{a-zA-Z}={A-Za-z}'
setopt SHARE_HISTORY EXTENDED_HISTORY INC_APPEND_HISTORY
unsetopt BEEP

# Prompt.
if command -v starship >/dev/null 2>&1; then
  eval "$(starship init zsh)"
fi

# Tool integrations. All guarded; missing tools never break the shell.
if command -v zoxide >/dev/null 2>&1; then
  eval "$(zoxide init zsh --cmd j)"
fi
if command -v atuin >/dev/null 2>&1; then
  eval "$(atuin init zsh --disable-up-arrow)"
fi
if command -v mise >/dev/null 2>&1; then
  eval "$(mise activate zsh)"
fi

# Orrery aliases.
alias o='orrery'
alias od='orrery doctor'
alias oi='orrery install'
alias oa='orrery apps'
alias op='orrery projects'
alias oo='orrery open'
alias oconfig='orrery config --show'
alias octl='orrery'
alias c='clear'
alias ..='cd ..'
alias ...='cd ../..'
alias lg='lazygit'
alias t='tmux'
alias ta='tmux attach -t'
alias tn='tmux new-session -s'
alias sesh='sesh connect "$(sesh list --json | jq -r ".[].name" | fzf)"'

# Vim-style keybindings.
bindkey -v
bindkey '^P' up-history
bindkey '^N' down-history
bindkey '^?' backward-delete-char
bindkey '^w' backward-kill-word
bindkey '\e[3~' delete-char

# fzf widgets.
if command -v fzf >/dev/null 2>&1; then
  [ -f "${HOME}/.fzf.zsh" ] && source "${HOME}/.fzf.zsh"
  bindkey -M vicmd '^f' fzf-file-widget 2>/dev/null || true
fi

[ -f "${HOME}/.config/orrery/overrides.zsh" ] && source "${HOME}/.config/orrery/overrides.zsh"

if [ -t 1 ] && [ "${ORRERY_WELCOME:-1}" = "1" ]; then
  printf '\033[38;2;139;124;246m◆\033[0m \033[38;2;196;181;253mOrrery\033[0m · \033[38;2;107;104;128mtype "orrery" for commands\033[0m\n'
fi
