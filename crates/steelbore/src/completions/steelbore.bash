# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Bash completion for steelbore. The candidates come from the command
# registry at the moment you press Tab, so new drop-ins complete at once.
# Load it from ~/.bashrc:
#   source <(steelbore completion bash)

_steelbore() {
    # The words come from the line itself, split on blanks only: Bash's own
    # COMP_WORDS also breaks at `=`, which would part `--format=json`.
    local IFS=$' \t\n'
    local line=${COMP_LINE:0:COMP_POINT}
    local -a words
    read -ra words <<<"$line"
    case $line in *[[:space:]]) words+=("") ;; esac
    local current=${words[${#words[@]}-1]}
    # Bash replaces only its own current word, which starts after the last
    # `=`; each candidate is cut down to match it.
    local strip=${current%"${COMP_WORDS[COMP_CWORD]}"}
    local found
    found=$(steelbore __complete -- "${words[@]:1}" 2>/dev/null) || return 0
    COMPREPLY=()
    if [ -n "$found" ]; then
        mapfile -t COMPREPLY <<<"$found"
        COMPREPLY=("${COMPREPLY[@]#"$strip"}")
    fi
}
complete -o default -F _steelbore steelbore
