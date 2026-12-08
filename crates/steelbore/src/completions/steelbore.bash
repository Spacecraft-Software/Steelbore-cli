# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Bash completion for steelbore. The candidates come from the command
# registry at the moment you press Tab, so new drop-ins complete at once.
# Load it from ~/.bashrc:
#   source <(steelbore completion bash)

_steelbore() {
    local found
    found=$(steelbore __complete -- "${COMP_WORDS[@]:1:COMP_CWORD}" 2>/dev/null) || return 0
    COMPREPLY=()
    if [ -n "$found" ]; then
        mapfile -t COMPREPLY <<<"$found"
    fi
}
complete -o default -F _steelbore steelbore
