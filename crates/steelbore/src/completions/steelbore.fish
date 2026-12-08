# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Fish completion for steelbore. The candidates come from the command
# registry at the moment you press Tab, so new drop-ins complete at once.
# Save it where Fish looks for completions:
#   steelbore completion fish > ~/.config/fish/completions/steelbore.fish

function __steelbore_complete
    set -l before (commandline -opc)
    # An empty substitution is no argument at all, but steelbore needs the
    # empty word to know a new one starts.
    set -l current (commandline -ct)
    if test (count $current) -eq 0
        set current ""
    end
    steelbore __complete -- $before[2..] $current 2>/dev/null
end

complete -c steelbore -f -a '(__steelbore_complete)'
