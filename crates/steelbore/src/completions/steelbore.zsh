#compdef steelbore
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Zsh completion for steelbore. The candidates come from the command
# registry at the moment you press Tab, so new drop-ins complete at once.
# Save it as _steelbore in a directory on $fpath, or source it after
# compinit:
#   steelbore completion zsh > ~/.zfunc/_steelbore

_steelbore() {
    local -a found
    # The current word only up to the cursor: compadd matches the rest.
    found=("${(@f)$(steelbore __complete -- "${(@)words[2,CURRENT-1]}" "$PREFIX" 2>/dev/null)}")
    found=(${found:#})
    if (( ${#found} )); then
        compadd -a found
    else
        _files
    fi
}

if [ "$funcstack[1]" = "_steelbore" ]; then
    _steelbore "$@"
else
    compdef _steelbore steelbore
fi
