# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Nushell completion for steelbore. The candidates come from the command
# registry at the moment you press Tab, so new drop-ins complete at once.
# Save it and source it from config.nu:
#   steelbore completion nushell | save -f ($nu.default-config-dir | path join steelbore.nu)
#   source steelbore.nu

# Nushell hands over the words as it parsed them, quotes included; the
# quotes are dropped so `'command'` matches `command`.
def "nu-complete steelbore" [spans: list<string>] {
    let words = ($spans | skip 1 | each {|w| $w | str trim --char "'" | str trim --char '"' })
    let answer = (^steelbore __complete -- ...$words | complete)
    if $answer.exit_code == 0 { $answer.stdout | lines } else { [] }
}

# One completer for the whole command, so flags complete as well as words.
@complete "nu-complete steelbore"
extern "steelbore" [...args: string]
