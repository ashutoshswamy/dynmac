<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/dynmac-lockup-dark.svg">
    <img src="logo/dynmac-lockup.svg" alt="dynmac" height="72">
  </picture>
</h1>

A Dynamic Island for the MacBook notch. It shows what your AI agents are doing and the song that is playing.

**[Try it in your browser at dynmac.ashutoshswamy.in](https://dynmac.ashutoshswamy.in)**

- **Know when it's done.** The notch opens when Claude Code, Codex, OpenCode or Antigravity finishes a task.
- **Know when it needs you.** Claude Code and Codex waiting for permission show up at once.
- **See limits coming.** Session and weekly limits, with alerts at 80% and 95%.
- **Control the music.** Play, skip and seek in Spotify or Apple Music. The island takes its color from the cover.

It is a native AppKit app written in Rust.

## Install

You need a Mac with Apple silicon (M1 or later) and macOS 13 or later. Without a notch, the island hangs from the top edge of the screen.

1. **Download [dynmac.dmg](https://github.com/ashutoshswamy/dynmac/releases/latest/download/dynmac.dmg)** and open it.
2. **Drag dynmac onto the Applications folder** in the window that opens. Then eject the dynmac disk in Finder.
3. **Open dynmac** from Applications. The first time, macOS says it cannot check the app, because it is not notarized by Apple. To allow it:
   1. Close the message. Do not move the app to the Trash.
   2. Open System Settings > Privacy & Security and scroll down to Security.
   3. Next to the message about dynmac, click **Open Anyway** and confirm.

   If macOS still does not let it run, paste this into Terminal, then open dynmac again:

   ```sh
   xattr -dr com.apple.quarantine /Applications/dynmac.app
   ```

   It removes the "downloaded from the internet" mark from dynmac, so macOS skips its check for this one app. Use it only if you trust where your copy came from.
4. **Look at the notch.** That is where dynmac lives: it has no Dock icon and no window. Hover over it to open the panel.
5. **Allow music control** when macOS asks whether dynmac may control Spotify or Music. Without it, songs do not show.

Claude Code, Codex, OpenCode and Antigravity need no setup. dynmac reads what they already save on your Mac.

### Optional

- **Start with your Mac:** right-click the island, choose Settings, tick "Start at login" and press Save.
- **"Needs you" alerts** when Claude Code or Codex waits for your permission: paste this into Terminal. [What it changes](#needs-you-alerts)

  ```sh
  /Applications/dynmac.app/Contents/MacOS/dynmac --install-hooks
  ```

### Update

Right-click the island and choose Quit, then drag the new dynmac to Applications and choose Replace. Your settings stay. macOS may block the first launch and ask about music control again.

### If something is wrong

| Problem | Fix |
| --- | --- |
| No Open Anyway button | Open dynmac once more, then look again. The button appears only after a blocked launch. Or use the `xattr` command from step 3. |
| Nothing at the notch | Check that dynmac is running in Activity Monitor. With several screens, it uses the one with a notch. |
| No song | Play something in Spotify or Music. Then check System Settings > Privacy & Security > Automation: the player under dynmac must be on. |
| No "needs you" alerts | Run the command above again, for example after moving the app. In Codex, also type `/hooks` and trust the hook. |

### Uninstall

1. If you turned on "Start at login", turn it off in Settings and press Save.
2. If you turned on "needs you" alerts, run `/Applications/dynmac.app/Contents/MacOS/dynmac --remove-hooks`.
3. Right-click the island, choose Quit, and drag dynmac from Applications to the Trash.
4. To remove its settings too, run `defaults delete local.dynmac` and delete `~/Library/Application Support/dynmac` if it is there.

### Build it yourself

You need [Rust](https://rustup.rs) and the Xcode Command Line Tools (`xcode-select --install`).

```sh
./bundle.sh && open dynmac.app   # the app
./installer.sh                   # the app and dynmac.dmg; also needs Python 3
```

If you have an Apple Development certificate, `bundle.sh` signs with it and macOS remembers your permissions after a rebuild. The app inside `dynmac.dmg` is signed without a certificate, so your name and email stay out of it. The app icon is made from `logo/dynmac-icon.svg`.

## Using it

Hover to expand. Right-click for Settings and Quit.

![The open panel: the song on top, then each agent with its tasks, tokens and limits, then a chart of the last 7 days](docs/panel.png)

- **Music:** click or drag the progress bar to seek, click the cover to open the player.
- **Tasks:** click a task, or its alert, to go to it. VS Code opens the chat and the desktop apps come to the front. For a terminal, only the app comes to the front, not the tab.
- **Chart:** tokens of the last 7 days. Point at a bar for that day.

### Alerts

![Two alerts dropping down from the notch: Codex is done, and Claude Code needs you](docs/alerts.png)

The notch drops down when a task is done, an agent needs you, a limit passes 80% or 95% or resets, or a new song starts. Switch each one off in Settings, where the sounds are too.

### Settings

![The Settings window: agents to show, panel width, alerts and sounds](docs/settings.png)

Changes apply when you press Save; closing the window drops them. Reset to Defaults fills in the original values, which you then save.

The pictures show the app with sample data.

## Agents

| Agent | Tokens and tasks from | Limits from |
| --- | --- | --- |
| Claude Code | `~/.claude/projects/**/*.jsonl` | `claude -p /usage` (spends no tokens) |
| Codex | `~/.codex/sessions/**/*.jsonl` | `codex app-server` |
| OpenCode | `~/.local/share/opencode/opencode.db` | |
| Antigravity CLI | `~/.gemini/antigravity-cli` | |

- OpenCode and Antigravity appear once they were used today.
- Interrupted and failed turns do not count as done. A task that is silent for ten minutes is treated as stopped.
- "Tokens today" is uncached input + cache writes + output.
- Session is the 5-hour limit, Week the 7-day limit. They refresh every five minutes and after each task.
- `dynmac --print` shows the raw numbers.

## "Needs you" alerts

`--install-hooks` adds a `PermissionRequest` hook to `~/.claude/settings.json` and `~/.codex/hooks.json`, and saves the previous version beside each as `*.before-dynmac`. The hook only notes the time and the tool's name; it never answers the request. `--remove-hooks` takes it out again.

- Codex runs a new hook only after you trust it: type `/hooks` in the Codex CLI.
- Run `--install-hooks` again if you move the app.

## Privacy

Logs are read locally. Only the agents' own CLIs contact their services, using your existing login.

## Credits

- Logo and installer typeface: [Host Grotesk](https://github.com/Element-Type/HostGrotesk), SIL Open Font License.
- Agent and Spotify logos belong to their owners. dynmac is not affiliated with them.

## License

[MIT](LICENSE). It does not cover what belongs to others: the agent and player logos and the typeface listed under Credits.
