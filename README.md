<img src="packaging/macos/AppIcon-dark.png" alt="BlazeStitch app icon: embroidered BS monogram" width="160" height="160">

# BlazeStitch

**BlazeStitch is an independent fork of [ZigZag](https://github.com/simpsoka/zigzag)**,
the embroidery editor by [simpsoka](https://github.com/simpsoka) and its contributors.
It is developed separately by **Oskar Moszczyński ([BlazeCode](https://github.com/BlazeCodePL))**,
is **not affiliated with, endorsed by, or supported by the ZigZag project**, and has no
connection to zigzag.diy. If something is broken here, report it
[here](https://github.com/LordTricker/BlazeStitch/issues), not to the ZigZag authors.

- Original project: **ZigZag**, <https://github.com/simpsoka/zigzag> (Apache-2.0)
- This fork: <https://github.com/LordTricker/BlazeStitch>
- The full Git history of the original is kept; the `upstream` remote points at it.
- All the original code, credits and licenses are preserved: see [LICENSE](LICENSE),
  [NOTICE](NOTICE) and [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

BlazeStitch is a visual embroidery editor. Turn SVG artwork into stitches, fine-tune
them in the editor, and export for your machine or send them there directly. It has
**MCP (Model Context Protocol)** support built in, so an AI agent can work on the design
alongside you. It is written in Rust.

## What is different from ZigZag

| Area | BlazeStitch |
|---|---|
| Name, logo, colours | Embroidered BS monogram and violet BlazeCode palette |
| Identifiers | `pl.blazecode.blazestitch`, `blazestitch://` links, own settings folder (`%APPDATA%\BlazeStitch`), own installer ID. Installs next to ZigZag without touching it |
| Updates | Looks at **this repository's** GitHub Releases (release builds only), never at ZigZag's |
| Online services | None. The sharing, accounts, Cloud Designs and font catalogue of zigzag.diy are not used |
| Create Border | Select objects and use the stitch icon to add a separate running, satin or blanket stitch layer around their combined edges. |
| PP1 hoop display | Outline > Hoop dimensions stores four measured rim gaps per size. The initial 5 mm gap is illustrative. |
| Brother Skitch trial run | **Design Area** previews bounds with a 0-5 mm margin. **Whole Hoop** requests a physical trial. |
| Brother Skitch Bluetooth | Replies are matched to their commands, silent commands are retried, the link reconnects, and a log is kept |
| Releases | Windows x64 builds from GitHub Actions |

Details, and the hardware status of each change, are in the [CHANGELOG](CHANGELOG.md)
and in [docs/hardware-status.md](docs/hardware-status.md).

## Hardware verification status

Keep the full hoop clear for all trials. The observed full-hoop motion
used the original trial command. A PP1 user confirmed the standalone bounded command on their machine.

| Feature | Status |
|---|---|
| **Standalone Outline** | Bounded trial (0x0710) confirmed by one PP1 user. |
| **Design Area** | Screen preview only. The PP1 traced the full hoop in a user test. |
| Trial run **Whole Hoop** | Same command as before; behaviour as in ZigZag |
| Bluetooth retries, reply matching, reconnect, log | **Unverified** on hardware |
| Upload, sewing, thread-break recovery | Inherited from ZigZag (which reports testing on a real PP1) |

## What it does

- **Draws like Illustrator:** Pen, Curvature, Brush, Shape Builder, Pathfinder, smart
  guides, groups and layers.
- **Digitizes:** tatami fills, satin, running stitch, appliqué, motifs, cross-stitch and
  more, with underlay, pull compensation and fabric presets.
- **Sets lettering** in system fonts, added fonts or Embrilliance BX fonts.
- **Traces images:** logos and photos become flat shapes in real thread colours.
- **Checks before you sew:** issues shown on the canvas, stitch player, density map.
- **Opens** PES, PEC, DST, EXP, JEF, VP3, ZHS and CSE files; **exports** PES, PEC, DST,
  EXP, JEF and VP3.
- **Sends to machines:** a Brother Skitch (PP1) over Bluetooth, or a Brother or Baby Lock
  machine over Wi-Fi or USB.

## Download

Windows x64 builds (installer and zip, with Bluetooth support) are on the
[Releases page](https://github.com/LordTricker/BlazeStitch/releases/latest). Checksums are
in `SHA256SUMS-windows.txt` on each release. Releases are not code-signed, so Windows
SmartScreen may warn on first run ("More info" then "Run anyway").

The inherited macOS and Linux packaging scripts are kept in `packaging/`, but BlazeStitch
does not publish or test those builds.

## Connect an agent

With BlazeStitch open, its MCP server is at `http://127.0.0.1:7878/mcp`. For Claude Code:

```sh
claude mcp add --transport http blazestitch http://127.0.0.1:7878/mcp
```

## Use the command line

```sh
blazestitch convert logo.svg -o logo.pes -o preview.png   # artwork to stitches
blazestitch info logo.svg                                 # stats and checks
```

## Documentation

| | |
|---|---|
| [The studio](docs/studio.md) | Every tool, panel and setting |
| [Stitches](docs/stitches.md) | The stitch types, and how a design is planned |
| [Satin Path](docs/satin-path.md) | Satins with stitch directions you draw |
| [Stitch limits](docs/stitch-limits.md) | Check designs against a shop's limits |
| [Machines](docs/machines.md) | Sending over Bluetooth, Wi-Fi and USB, and simulating a transfer |
| [Agents](docs/agents.md) | Connecting over MCP, and the tools |
| [Command line](docs/command-line.md) | `blazestitch`, and stitch settings in SVG layer names |
| [Comparison](docs/comparison.md) | Beside Ink/Stitch and Hatch |
| [Development](docs/development.md) | Building, the code, tests and the Mac app |

## Build from source

You need Rust 1.95 or later and, on Windows, the MSVC build tools.

```sh
cargo run --profile trial --features gui,ble --bin blazestitch-studio   # development
cargo build --release --features gui,ble                                # release, with Bluetooth
```

What each system needs is in [Development](docs/development.md). A build made from
source does not check for updates; only the release builds made by the
[Windows release workflow](.github/workflows/windows-release.yml) do.

## Privacy

BlazeStitch works without an account, sends no usage statistics or crash reports and keeps
your designs on your computer. A release build asks GitHub (this repository's releases)
whether a newer version exists. Settings › General turns that off.

## License and attribution

BlazeStitch is licensed under the **Apache License 2.0**, as is the original ZigZag.
Copyright of the original code belongs to the ZigZag authors and contributors; changes in
this fork are copyright Oskar Moszczyński (BlazeCode) and contributors. Modified source
files carry a notice saying so, and the complete record of changes is this repository's
Git history (`git diff upstream/main`). See [NOTICE](NOTICE) for the credits of the
projects ZigZag itself builds on.

"ZigZag" and its icon, wordmark and colour scheme belong to the ZigZag project and are not
used here. Apache 2.0 grants no trademark rights (section 6).
