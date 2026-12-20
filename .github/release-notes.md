Browse every AI coding-agent session on your machine and move one into another agent to keep going.

## Which file do I download?

| Your system | Download | Then |
|---|---|---|
| **Windows** | `msess___VERSION___x64-setup.exe` | Run it. (`.msi` also works.) |
| **macOS, Apple Silicon (M1–M4)** | `msess___VERSION___aarch64.dmg` | Open it and drag msess into Applications. |
| **macOS, Intel** | `msess___VERSION___x64.dmg` | Open it and drag msess into Applications. |
| **Ubuntu / Debian** | `msess___VERSION___amd64.deb` | `sudo apt install ./msess___VERSION___amd64.deb` |
| **Fedora / openSUSE** | `msess-__VERSION__-1.x86_64.rpm` | `sudo dnf install ./msess-__VERSION__-1.x86_64.rpm` |
| **Any Linux, no root** | `msess-__VERSION__-linux-x86_64.tar.gz` | Extract, then `./install.sh`. Adds the app to your launcher and the `msess` CLI to `~/.local/bin`. Needs webkit2gtk-4.1 installed. |
| **Any Linux, portable** | `msess___VERSION___amd64.AppImage` | `chmod +x` it and run it. |

**First launch on macOS and Windows:** the builds are not code-signed yet.
- macOS: right-click msess in Applications → **Open** → **Open**. Or run `xattr -dr com.apple.quarantine /Applications/msess.app`.
- Windows: if SmartScreen appears, click **More info** → **Run anyway**.

Everything stays on your machine. msess has no accounts and sends nothing anywhere.
