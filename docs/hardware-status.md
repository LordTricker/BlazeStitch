# Hardware verification status

BlazeStitch is developed without a Brother Skitch (PP1) to hand. A change that
sends commands to a machine is only **verified** once it has been run on a
physical machine. This page lists what has not been.

## What is known about the protocol

The Skitch's Bluetooth LE protocol was reverse-engineered by others (see
[NOTICE](../NOTICE)). Commands BlazeStitch uses are the ones Brother's Artspira app
sends, as [Respira](https://github.com/jhbruhn/respira) documents them. No command
was invented for this fork. The commands that make the machine move are the
inherited ones: `MASK_TRACE` (trial run), `START_SEWING`, and
`NEEDLE_MODE_INSTRUCTIONS` (go to a stitch while paused, also used to back up over
a thread break). BlazeStitch sends no jog or free-move command.

`MASK_TRACE` (0x0704, payload `00`) starts the machine's own trial run after the
machine's Accept button is pressed. Respira describes it as a check that "the whole
embroidery area is accessible". What area the firmware goes around is decided by the
machine, and is **not documented**. Reports of it going around the whole 100 x 100 mm
field are consistent with that.

## Unverified on hardware

| Change | What it does | What to test |
|---|---|---|
| Trial run **Design Area** (default) | Sends the design's real needle extent (placement, rotation and size as laid out, plus a 0 to 5 mm margin, never past the frame) in the corner fields (`top_left`, `bottom_right`) of the existing `LAYOUT_SEND` command, then runs `MASK_TRACE` as before | Does the hoop go around the design's box instead of the whole field? If the firmware ignores those fields, the trace stays as before, and a command to trace an arbitrary box would have to be found by capturing Artspira (`blazestitch capture`) |
| Trial run margin | Same, with the margin added on each side | Margin 0, 2.5 and 5 mm: box grows as set and stops at the frame |
| Trial run **Whole Hoop** | Sends the layout exactly as ZigZag did | Same behaviour as ZigZag |
| Changing the trial setting after sending | The design is sent again (the known upload sequence) so the machine gets the new box | Trial Again after changing the area |
| Bluetooth reply matching | A reply is only accepted when it starts with the id of the command asked | Long job, polling: no "no answer in time" from stale replies |
| Bluetooth retries and reconnect | A silent command is asked again (up to three times) after the link is put right; three failed polls in a row trigger a reconnect before the machine is called lost; upload chunks are sent again if the link hiccups | Walk away from the machine and back; switch the machine's Bluetooth off and on during a job |
| Bluetooth log | `skitch-bluetooth.log` in BlazeStitch's settings folder (`%APPDATA%\BlazeStitch`) | Attach it to a bug report |

## What the trial run can and cannot promise

BlazeStitch cannot make the needle go anywhere the machine's firmware does not take it.
The trial run is a machine function: it does not sew, pierce the fabric or use thread.
BlazeStitch never sends a jog or move command and never sends coordinates outside the
frame's field (clamped to 35 mm from the centre for the 70 mm frame, 50 mm for the 100 mm
frame).

## Reporting a result

Please open an issue with the machine's firmware version (shown in the Skitch window's
machine details), what the hoop did, the trial setting used, and the
`skitch-bluetooth.log`. A result moves a row from this page to the CHANGELOG as verified.
