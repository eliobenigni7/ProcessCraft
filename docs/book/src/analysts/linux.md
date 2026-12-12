# ProcessCraft on Linux

The Linux x86_64 archive includes the desktop app and the headless command-line tool.
Use a recent glibc-based distribution. The desktop needs a graphical session, OpenGL,
the Wayland client library and a working desktop portal for file choosers. The CLI
can run without a display. The archive uses your system libraries.

For X11 on Debian or Ubuntu, install the keyboard and window system libraries if missing.

```sh
sudo apt install libxkbcommon-x11-0 libx11-xcb1 libxcursor1 libxi6 libxrandr2
```

The app loads the X11 keyboard library at runtime, so it may be absent from `ldd` output.

## Run from the extracted folder

Download the archive and its matching checksum to the same folder. From that folder run

```sh
sha256sum -c processcraft-0.3.0-linux-x86_64.tar.gz.sha256
tar -xzf processcraft-0.3.0-linux-x86_64.tar.gz
cd processcraft-0.3.0-linux-x86_64
./processcraft
```

A matching checksum verifies the download against the checksum file. The archive is
unsigned. Obtain both files from a trusted source.

To open a project or a BPMN file, pass its path as the first argument.
Use quotes for paths containing spaces. For example, run
`./processcraft "$HOME/Documents/Purchase approval.bpmn"`.
For command-line help run `./processcraft-cli --help`.

## Optional desktop launcher

Move the extracted folder to its permanent location, then run `./install.sh` inside it
as your regular user. This creates a ProcessCraft menu entry, links the icon into your
user icon theme and links both programs into `~/.local/bin`. It respects an absolute
`XDG_DATA_HOME` for the launcher and icon. The helper leaves existing shortcuts in
place and stops if a destination is already occupied. Keep the extracted folder in place.

If the command is missing in your terminal, run `export PATH="$HOME/.local/bin:$PATH"`.
If the menu entry has not appeared, sign out and back in.

To remove the shortcuts or upgrade, run `./install.sh --uninstall` from the original
folder before deleting it. Only matching shortcuts are removed. Projects and settings
are kept. To upgrade, extract the new archive into its own folder and run its installer.

## Troubleshooting

- If the program reports a missing library, run `ldd ./processcraft` on your trusted
  binary to identify missing packages. A newer glibc requirement calls for a newer
  distribution or a local build from source.
- If the file chooser does not appear, check that `xdg-desktop-portal` and the backend
  for your desktop are running in the same user session.
- For a blank window with Mesa drivers, try `LIBGL_ALWAYS_SOFTWARE=1 ./processcraft`
  to isolate GPU driver issues.

## Storage and automation

Keep projects in a trusted local directory. ProcessCraft uses a persistent `.lock` file next to
the project. The operating system releases the lock on exit. Leave the sidecar in place.
The writer checks for external edits before replacing a file and syncs the containing directory
afterward. New files are private to the user. Replacing a file retains ordinary read/write
permission bits. Use ordinary user-owned files without links, extended ACLs or special metadata.
Network drives and synchronised folders are outside the tested scope.

Settings live in `$XDG_CONFIG_HOME/processcraft/settings.json` and recovery copies in
`$XDG_STATE_HOME/processcraft/recovery`. The defaults use `~/.config` and `~/.local/state`.
Keep these directories private. The CLI and standalone MCP server run on Linux.
Connecting MCP to the active desktop session currently requires Windows.
