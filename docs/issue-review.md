# WinRust issue review, 14 December 2026

This checklist covers the 45 issues open in Lemxy/WinRust at review time. It
records changes on the consolidated branch since `9185239` and the remaining
acceptance checks. The upstream issue tracker is unchanged.

## Changes ready for Windows testing

| Reports | Change | What to check |
| --- | --- | --- |
| #486 | Apply normal priority to shell tasks, from PR #496. | Register and repair the tasks, then inspect their priority. |
| #487 | Include the Windows 11 light and dark presets from PR #497. | Switch themes and reopen the bar and menus. |
| #448 | Add French using translations from PR #459 and fall back to English for missing strings. | Check the installer, language switching, accents and truncation. |
| #512 | Recognize Explorer's saved-window startup arguments in the current session. | Sign in with restored folders and watch for taskbar flashing. Verify folder windows survive. |
| #498 | Record the shell runtime instance started by WinRust and check its identity before release. | Install this build, quit or uninstall, and confirm the native taskbar and wallpaper return. Older untracked processes are outside this cleanup. |
| #516, #464, #443 | Guard the temporary Explorer handoff for Windows Settings. Respect native desktop mode and keep other frame hosts running. | Try Win+I twice, with and without WinRust Settings, then close it and check desktop input and wallpaper. |
| #513, #507 | Reserve CPU and memory label space. Add optional download and upload rates. | Check transitions between one and three digits and switching network adapters. |
| #510 | Invalidate decoded and resized photo caches on navigation. | Move quickly between large photos and delete the last photo during loading. |
| #518, #485, #508 | Use hosted app identities and prefer web app pins over the browser executable. | Compare multiple Sticky Notes windows, Store WhatsApp and a Brave web app alongside a normal Brave window. |
| #490 | Scale icons with the selected taskbar size. | Compare small and large bars at different display scales. |
| #509 | Offer Hibernate in the desktop Alt+F4 dialog on supported systems. | Compare the list with Windows power capabilities. |
| #500 | Make Alt+Space optional and keep the launcher available on shortcut conflict. | Toggle it while running. Try Win+S with another app holding Alt+Space. |
| #501 | Restore saved Search settings when removing the bar and keeping file search. | Verify the native search button, typing and the prior Windows Search startup mode. |
| #449 | Prefer a playing media session and refresh independently of radio queries. | Play in a browser while another session is paused. |
| #454 | Admit explicitly listed app windows and titleless fullscreen popups in the shared switcher and taskbar list. | Launch directly into borderless mode, switch away and back, and check overlay exclusion. |
| #499, #503 | Document Wallpaper Engine and independent docks in the README. Preserve native desktop mode during Settings handoff. | Check each monitor after sign-in. A third-party dock runs independently of topbar. |

## Partial coverage and pending work

| Reports | Remaining work |
| --- | --- |
| #506 | The shortcut conflict fix covers one launcher failure. The screenshot alone does not establish the cause of the Win+S report. |
| #451, #368 | Retest playback and Nagi tray registration before and after bar startup. Verify flashing and notification updates with the affected clients. |
| #470, #336 | Reproduce blank game and Brave windows after switching. Window enumeration alone cannot establish that rendering recovered. |
| #458, #436, #321, #174 | Retest the individual layout, pinning, opacity, hibernation, navigation and input requests. Several are independent features, including touchpad gestures. |
| #438, #365, #342 | Check the earlier menu, desktop label and file reveal changes at the reported DPI and from the affected calling application. |
| #418, #338, #331 | Reproduce startup, desktop and installer failures on the affected Windows versions with fresh logs and the installed component list. |
| #294, #225, #115 | Exercise Task View with Explorer replaced, Night Light across sleep on the affected GPU, Print Screen and connected phone browsing on Windows. |
| #275 | The Defender report needs the exact affected build, detection name and vendor review. |
| #266 | Third-party file picker integration remains open. |
| #502, #488, #517 | Screen recording, configurable process automation and privileged components, and a Linux port remain unimplemented. |

## Checks performed

The x86-64 Windows debug build includes the workspace, standalone search and
the installer with embedded payloads. Selected tests under Wine produced 161
passes, one failure and two ignored tests (the Explorer benchmark and live ZIP
test). The live WMI test was excluded. The failing Task Manager test,
`model::tests::details_show_the_commit_size`, also fails on the upstream
baseline under Wine because the reported process commit charge is zero.

In a separate Wine prefix the all-users installer created four applications
and their common Start menu shortcuts, repaired a missing shortcut, and removed
the applications and shortcuts while preserving neighboring files. Native
Windows shell replacement, service restoration, PowerShell restore points and
scheduled updates still need testing on Windows.
