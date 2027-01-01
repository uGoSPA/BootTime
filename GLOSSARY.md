# BootTime Glossary

Domain terminology for BootTime. Use these terms consistently across issues, docs, and code; avoid the listed synonyms.

## Boot Record

A finalized diagnostic summary of a single completed startup cycle, recording its boot type (cold boot, fast startup, hibernate resume, or unknown), start time, degradation status, **Boot Phases**, and counted startup applications. It is emitted only after startup finishes and the system settles to idle, so the **Current Boot** may not yet have one.

_Avoid_: boot log entry, session record, diagnostic row.

## Current Boot

The startup cycle of the running system right now, anchored to when the operating system began starting and optionally accompanied by its **Firmware Time**. It may be newer than the latest **Boot Record** until the system settles to idle.

_Avoid_: latest boot (ambiguous with the newest finalized **Boot Record**), active session.

## Firmware Time

The elapsed duration from power-on until hardware firmware (BIOS/UEFI) hands control to the operating system kernel. It precedes every **Boot Phase** and is omitted when the platform does not report it.

_Avoid_: POST delay, boot time (ambiguous with total operating-system startup duration).

## Boot Phase

A named, timed stage of a **Boot Record** representing a distinct slice of startup work—such as kernel initialization, driver initialization, device setup, prefetch, session manager, logon, shell initialization, or the aggregate pre-desktop, post-desktop, and total intervals. **Boot Comparisons** evaluate each stage separately so gains and regressions are not masked by totals.

_Avoid_: step, milestone, bucket.

## Slowdown Item

A component—such as an application, driver, service, core system routine, prefetch task, policy, device, or session manager—that the operating system flagged as adding delay to a **Boot Record**, with both total duration and delay contribution. Some kinds are known to run before the desktop appears, while others lack a recorded start time and may reflect busy concurrent activity rather than a **Startup Item**.

_Avoid_: culprit, blocker, offending app.

## Logon Anchor

A timestamped marker emitted when the desktop shell completes sign-in processing for a user account. Attribution uses it to pick the single sign-in belonging to a **Boot Record** while excluding later sign-outs, re-logons, or user switches.

_Avoid_: logon event, session start, desktop timestamp.

## Run-Key Event

A trace record emitted during sign-in when the desktop shell (or its compatibility helper) starts or finishes launching a logon-run command. Pairing start and finish records yields launch timing relative to desktop appearance, though duration measures launcher handoff rather than application readiness.

_Avoid_: startup trace, launch metric, app-ready event.

## Shell-Core Snapshot

A bounded capture of recent **Logon Anchors** and **Run-Key Events** read from the operating system's short-lived rolling shell log. It records the oldest retained timestamp so older **Boot Records** are reported as out of range instead of claiming zero launches.

_Avoid_: shell dump, live log, event cache.

## Startup Item

A configured program, script, task, service, or extensibility entry capable of launching automatically at boot, sign-in, or shell load, characterized by its **Startup Source**, tier (default or advanced), scope (user or machine), enabled state, and modification safety level. It describes persistent configuration rather than an observed execution, which appears as a **Run-Key Event** or **Slowdown Item**.

_Avoid_: autorun, boot app (when referring to configured entries rather than counted or observed runs).

## Startup Source

A recognized operating-system mechanism from which **Startup Items** are discovered, grouped into a default tier of common user-facing launch mechanisms and an advanced tier of system or specialized extensibility mechanisms. Each source reports its own coverage status so partial or denied visibility is never mistaken for an empty list.

_Avoid_: provider, scanner, plugin.

## Change Baseline

A marker recorded automatically whenever a **Startup Item** is enabled or disabled, capturing the timestamp, item identity, **Startup Source**, and previous and new states. It anchors a before-and-after window for **Boot Comparisons** so subsequent startups can verify the actual impact of the change.

_Avoid_: snapshot (ambiguous with **Shell-Core Snapshot**), checkpoint, restore point.

## Boot Comparison

A structured delta comparing **Boot Phase** timings and **Startup Item** changes either between two individual **Boot Records** or between multi-boot averages bracketing a **Change Baseline**. Valid comparisons account for boot type so cold boots and fast startups are not conflated.

_Avoid_: diff, benchmark, regression report.

## History Archive

A portable, self-contained snapshot of locally preserved **Boot Records**, **Slowdown Items**, **Startup Item** inventories, and **Change Baselines** used for backup, migration, and conflict-aware import. It excludes machine-local runtime settings and is distinct from a short-lived **Shell-Core Snapshot**.

_Avoid_: history dump, backup json, export payload.
