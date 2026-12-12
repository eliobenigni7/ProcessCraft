# Linux desktop data locations

The desktop app stores preferences and recovery snapshots separately from project files.
The following paths follow the [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir-spec/latest/).

| Data | With an absolute XDG setting | Default |
| --- | --- | --- |
| Window size, theme, panels and recent file paths | `$XDG_CONFIG_HOME/processcraft/settings.json` | `~/.config/processcraft/settings.json` |
| Crash recovery snapshots and their metadata | `$XDG_STATE_HOME/processcraft/recovery/` | `~/.local/state/processcraft/recovery/` |

An empty or relative XDG setting selects the home-directory default for that setting.
If no absolute base is available, preferences stay in memory and the app reports a
recovery error. The app does not fall back to a shared temporary folder. Changing XDG
settings changes where the app looks on the next launch. Existing snapshots stay in
their original location.

## Permissions and troubleshooting

ProcessCraft creates missing directories with mode `0700` and new settings and snapshot
files with mode `0600`. The configuration folder containing `settings.json` and the
`recovery` folder must be owned by the current user with mode `0700`. The directory
walk rejects symbolic links and parent traversal. Ancestors must belong to the current
user or root. A group- or world-writable ancestor must have the sticky bit set.

If preferences reset or recovery reports a permissions error, check the selected XDG
paths, ownership and permissions. Point the affected variable to an absolute, trusted
local directory before launching again. The app leaves existing directory permissions
unchanged. Close the app before moving any recovery folder. Snapshots can contain
unsaved project data and original file paths.

## Verification

The `processcraft-io` tests in `linux_user` cover path selection, private creation,
directory links, shared parents and safe replacement of a linked settings destination.
The `settings` tests exercise persistence. The `recovery` tests exercise locking,
retention, migration, corruption, interruption and rejection of an untrusted store.
On Linux they also cover a store moved or made public between operations.
