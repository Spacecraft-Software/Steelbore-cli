# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Fish completion for steelbore. The candidates come from the command
# registry at the moment you press Tab, so new drop-ins complete at once.
# Save it where Fish looks for completions:
#   steelbore completion fish > ~/.config/fish/completions/steelbore.fish

function __steelbore_complete
    set -l before (commandline -opc)
    # Without an opening quote the word being typed matches its name.
    set -l current (commandline -ct | string replace -r -- "^['\"]" '')
    # An empty substitution is no argument at all, but steelbore needs the
    # empty word to know a new one starts.
    if test (count $current) -eq 0
        set current ""
    end
    steelbore __complete -- $before[2..] $current 2>/dev/null
end

complete -c steelbore -f -a '(__steelbore_complete)'
