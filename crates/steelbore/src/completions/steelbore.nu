# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Nushell completion for steelbore. The candidates come from the command
# registry at the moment you press Tab, so new drop-ins complete at once.
# Save it and source it from config.nu:
#   steelbore completion nushell | save -f ($nu.default-config-dir | path join steelbore.nu)
#   source steelbore.nu

def "nu-complete steelbore" [context: string] {
    let words = ($context | str trim --left | split row --regex '\s+' | skip 1)
    let answer = (^steelbore __complete -- ...$words | complete)
    if $answer.exit_code == 0 { $answer.stdout | lines } else { [] }
}

extern "steelbore" [...args: string@"nu-complete steelbore"]
