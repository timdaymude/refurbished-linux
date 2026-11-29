# Round 18.2 — the keyboard that stopped listening

Round 18.2 is the corrective round after the owner used r18.1 on Craig, the Acer
Chromebook with 2 GB of RAM. It fixes the four defects that were reported — a
keyboard that stopped responding, a taskbar that moved, generic application
icons, and a desktop without file management — and the file manager's Rename
dialog, which turned out to be the same bug as the keyboard.

Nothing was redesigned. The bootloader, the installer, the wallpapers, the
12-hour clock, automatic security updates, the five-second notifications,
archive handling, Mousepad, Brave, Bluetooth, Cockpit, snapping, multi-monitor
support and the rest of the Rust shell are r18.1's, with only the changes
described below.

| | |
|---|---|
| Image | `reawakening-os-0.3.0-r18.2-amd64.iso` |
| Size | 1,335,623,680 bytes |
| SHA256 | `86dbfe8ccc4b22bb35285b5c236b4d340a3870265ac7d7a9fbf1e6e90a7e72e7` |
| Rollback | r18.1 and every earlier release stay published |
| Branch | `refurb/0.3` |
| Release | <https://github.com/timdaymude/refurbished-linux/releases/tag/v0.3.0-r18.2> |

## 1. Keyboard input: the desktop kept it

**Cause, found and reproduced — not guessed.** Renaming a desktop icon put the
wallpaper's layer surface into `KeyboardInteractivity::Exclusive`. Exclusive
means the compositor must send *every* keystroke to that surface until the
client gives it up. The wallpaper is behind every window, so the text field
that was receiving the typing could not be seen, and the window in front of it
never got a key.

That is exactly what the owner described, and it is why "clicking in Brave's
address bar did not restore typing": a click focuses a window, but focus does
not override an exclusive layer grab. It is also why the file manager's Rename
dialog refused to accept text. The keyboard "eventually returned after closing
other windows" because our shell's desktop rescanned on file changes, which
cleared the rename — and with it the grab.

Reproduction in the emulator, on the published r18.1 ISO:

1. right-click the desktop → **New Text Document** (the name field opens);
2. click into PCManFM → **Rename…** and type `ZZZ`;
3. nothing appears in the dialog. Press **Escape** (the shell consumes it, the
   rename is cancelled);
4. the same click and `ZZZ` now type `Docs2ZZZ`.

There was a second half to it. When one of the shell's own panels (launcher,
quick settings, power confirmation) closed, labwc could leave the seat's
keyboard focus on the layer surface that had just been destroyed. The window
still looked focused, clicking it changed nothing, and typing went nowhere.

The rule now is: **the wallpaper holds the keyboard for exactly as long as a
name is being typed on it, and no longer.**

- it is taken exclusively when the field opens, so the first character lands in
  it even though no click has happened since;
- it is given back the moment the compositor says the keyboard has moved
  (`wl_keyboard::leave`) — which is exactly what happens when the user clicks a
  window — and the rename is committed at that point;
- pressing anywhere else on the desktop also commits and releases;
- if the rename ends for any other reason, the interactivity is dropped in the
  same loop; the shell never leaves a state behind that has no reason to exist;
- when a panel closes without starting anything, the shell explicitly asks the
  compositor to focus the active window instead of assuming labwc puts the
  keyboard back. When a panel closes *because an application was launched*, it
  keeps its hands off and lets the new window take the keyboard.

There was a second way for the keyboard to look dead, and the emulator caught
it: a panel that opens but never draws. `Super + Space` goes through the shell's
command socket, and the launcher's first frame is a full-screen shared-memory
buffer. On a tight 2 GB session that allocation can fail, and the old code
returned without a word: the panel existed, held an *exclusive* keyboard grab,
and showed nothing. Typing then went into an invisible search field — in the
emulator, `Enter` launched Brave with the text that was meant for the terminal.
`redraw` now records the failure, and `pump` retries any configured surface that
has never had a buffer once a second, so the panel appears as soon as memory
allows instead of holding a keyboard nobody can see.

There is deliberately **no timer**. The first version of this fix went back to
on-demand 1.5 s after the field opened, and the emulator caught it immediately:
pausing two seconds before typing left a field that looked active but sent the
keys to the window behind it. A slow 2 GB machine makes that pause normal, so
the field keeps the keyboard until something real takes it away.

Typing a name now also behaves: the field opens with the old base name
"selected", so the first character replaces it and the extension stays —
`notes.txt` becomes `budget.txt`, not `notes.txtbudget`. Backspace clears the
selection first and never eats the extension by accident. Escape cancels,
Enter commits, and a click elsewhere commits.

Code: `session/mod.rs` (`DeskKeys::Off`/`Held`, `set_desk_keyboard`,
`refocus_active_toplevel`, the `Leave` arm, the watchdog in `pump`,
`launching`), `desktop.rs` (`begin_rename`, `rename_char`, `rename_backspace`).

## 2. The taskbar group is centred, and stays centred

r18.1 measured and drew the group, but its clamp could still slide the whole
group to the left edge when it did not fit, which is the alignment the owner
described. The geometry is now one pure function, `ui/bar.rs::layout`, with five
unit tests:

- the launcher, the pinned applications and the running applications are one
  group, centred on the full screen width (group centre == screen centre for
  0–8 running applications);
- an icon that does not fit is **dropped from the end**; the group never moves
  to left alignment while **Center** is selected;
- with 42 applications on a 1280 px screen the group is still centred and still
  clear of the status cluster;
- **Left** (Settings → Appearance) still starts the group at the screen edge,
  and the choice is still remembered in `~/.config/reawakening/taskbar`;
- the layout is the same on 1024, 1366 and 1920 px screens.

One icon is drawn per application, grouped by the *resolved* desktop entry
rather than the raw protocol string, so two windows of one program (Wayland and
XWayland alike) share one icon.

Note on what "centred" means: a centred group grows both ways, so the launcher
moves half an icon's width to the left for each application that opens. That is
the price of centring, and it is what Windows 11 does. The group's centre stays
on the middle of the screen; it never drifts into left alignment. Anyone who
wants the launcher pinned at the left edge can choose **Left** in Settings →
Appearance.

## 3. Every application gets its own icon

The bar had its own, much shorter keyword table than the launcher, so programs
the catalogue *did* know about still drew the same four-square placeholder.
`apps::scan()` also sorts by name, so `foot` matched the upstream *Foot* entry
before *Terminal*, and neither name was in the bar's table.

Now the launcher and the taskbar use one lookup, `ui::glyph_for_window`, which

- matches the window's `app_id` to a desktop entry — by id, by the command's
  basename, or by `StartupWMClass`, which is what an X11 client reports;
- maps that entry's id, name, command and icon name through one keyword table;
- falls back to the window's own id and title only when there is no entry.

Four glyphs were added (a play screen for media, a lidded box for archives, and
scissors and a clipboard for the desktop's cut/copy/paste menu), so no
application in the image shares another's icon:

| Application | Window id | Icon |
|---|---|---|
| Brave | `brave-browser` | globe |
| Files | `pcmanfm` | folder |
| Terminal | `foot` | terminal prompt |
| Text Editor (Mousepad) | `org.xfce.mousepad` / `mousepad` | document |
| Settings | `refurb-settings` | gear |
| Install Reawakening OS | `calamares` | download arrow |
| Jellyfin Media Player | `com.github.iwalton3.jellyfin-media-player` | play screen |
| Xarchiver | `xarchiver` | archive box |
| Bluetooth Manager | `blueman-manager` | Bluetooth rune |
| Volume Control | `pavucontrol` | speaker |
| Software | `org.gnome.Software` | store |

Test: `ui::tests::common_applications_get_their_own_icon` walks all of them.

## 4. Desktop files behave like files

Right-clicking an icon on the desktop now offers the full set, and each item is
one filesystem call — no background service, no second desktop manager:

- **Open**, **Rename…**;
- **Cut** and **Copy**, which remember the file without touching it;
- **Paste** on the empty desktop, which copies or moves, and **never
  overwrites**: a second `notes.txt` becomes `notes 2.txt` (a folder is copied
  with its contents, a symlink stays a symlink);
- **Move to Trash** (the existing freedesktop trash, with its `.trashinfo`);
- **Delete Permanently**, which first shows a card with **Cancel** and **Delete
  permanently**; the card takes no keyboard, so it cannot repeat the bug in
  section 1, and a delete is refused for anything that is not in `~/Desktop`;
- **Properties**: name, type, size, modification time, location and permissions,
  read from the filesystem when the card opens.

The clipboard is the desktop's own and holds one file at a time. A cut is spent
once it is pasted. The desktop menu greys **Paste** out when there is nothing to
paste, instead of silently doing nothing.

Code: `desktop.rs` (`Clipboard`, `paste_into`, `delete_in`, `properties`),
`ui/deskicons.rs` (menu and cards), new actions in `ui/mod.rs`.

Tests: a copy does not overwrite and leaves the original alone; a cut moves the
file and cannot be pasted twice; a folder copies with its contents; permanent
delete removes a desktop file and refuses a path outside the desktop; the delete
card registers *both* the delete and the cancel (and never the delete alone);
typing replaces the old base name and backspace keeps the extension.

## 5. PCManFM's Rename dialog

No separate workaround was written. The dialog refused typing because the
desktop was holding the keyboard exclusively; with that fixed it accepts text
the first time, including after other windows have been opened and closed. The
test is in the list below.

## Verified in the emulator

Booted from the final r18.2 ISO in QEMU (SeaBIOS, 2 GB, 1280×800), with the
shell binary that is inside that ISO (`usr/bin/refurb-shell`, md5
`13ea69ecc86155d9cc9de828afccf2e2`, read back out of the squashfs):

- **typing in Brave's address bar** with the welcome page open (`reawak` appears
  in the omnibox) — the place where the owner's typing first stopped;
- **the launcher does not eat the keyboard**: open it from the bar, launch
  Terminal, type `echo hello-r182` and read the answer; then open and close the
  launcher and type `r182final` in Brave's address bar. The panel that used to
  stay invisible now appears, and the keys go where the pointer says;
- `Super + Space` opens the launcher while Super is genuinely held down. See the
  note below on repeating it;
- **the desktop-rename fault**: New Text Document → Rename → `budget` → the field
  shows `budget.txt` (old base name replaced, extension kept) → Enter → toast
  "Renamed to budget.txt". Immediately after that grab, PCManFM's own Rename
  dialog accepts `final` and produces `final.txt` — the dialog that refused
  typing on r18.1;
- the keyboard still types in the focused window after a run of renames and
  window closes (`typed after rename` landed in the front window);
- the taskbar at zero and several open applications (Files, Terminal, Settings,
  Text Editor, Brave): one centred group, one icon per application, each with
  its own glyph (Brave globe, Files folder, Terminal prompt, Settings gear,
  document for Text Editor), running markers under the running ones, clock and
  status on the right. Closing everything returns the group to the three pinned
  icons, still centred;
- right-click a desktop file: Open / Rename… / Cut / Copy / Move to Trash /
  Delete Permanently / Properties, with Paste on the empty desktop greyed out
  while the clipboard is empty;
- Mousepad opened from the launcher accepts text (`r18 keyboard works`).

## Not verified, and why

- **Craig itself.** This round was verified on a cold-booted ISO in an emulator
  with the same 2 GB of memory and 1280×800 panel, not on the Chromebook. The
  keyboard fault was a compositor/protocol bug, so it reproduces wherever labwc
  runs, but the owner's own hardware is still the real test.
- **Repeating `Super + Space`.** It opened the launcher from a cold session once
  Super was held properly, but QEMU's synthetic key injection dropped the
  modifier on repeated tries (space reached the page instead of forming the
  chord). The binding itself is r18.1's and unchanged, so this is recorded as
  verified once rather than as repeatedly tested.
- **Right Alt as Super.** The option is unchanged and still applied at sign-in;
  the emulator tests used the Windows key.
- **Multi-monitor.** Untouched; the bar is per-monitor in code and r18.1's
  multi-monitor behaviour stands, but no second display was attached here.
- **Bluetooth, Jellyfin through Brave, an actual security patch install.** No
  Bluetooth hardware, no Jellyfin server, no patch available on this date.
  These remain as described in r18.1's report.

## Files changed

Shell: `ui/bar.rs` (layout function and tests, shared glyphs), `ui/mod.rs`
(one icon table, `glyph_for_window`, new actions, tests), `icons.rs` (four new
glyphs), `apps.rs` (`StartupWMClass`), `session/mod.rs` (the keyboard state,
focus hand-back, `Leave`, watchdog, the retry for a surface whose first buffer
could not be allocated, new desktop actions),
`desktop.rs` (clipboard, paste, permanent delete, properties, rename
selection, tests), `ui/deskicons.rs` (menu, cards).

Build: `scripts/check-config.sh` (r18.1 check updated, new r18.2 group that also
fails if the timer or the on-demand state comes back).
