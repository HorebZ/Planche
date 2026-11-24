# Linux preview: tester guide

The Linux preview targets x86_64 Ubuntu/Kubuntu 24.04 and current Arch Linux.
GNOME and KDE desktop acceptance is in progress.

## Install

- On Arch, Ubuntu or Kubuntu, use the same x86_64 AppImage: `chmod +x Planche_*.AppImage`, then run it. Install `fuse2` on Arch or `libfuse2t64` on Ubuntu/Kubuntu 24.04 if FUSE is unavailable, or use `./Planche_*.AppImage --appimage-extract-and-run`.
- Start your desktop Secret Service provider: GNOME Keyring or KWallet with its Secret Service interface enabled. Unlock the default keyring when asked. There is no plaintext fallback.
- Install `wl-clipboard` for Wayland or `xclip` for X11, and `xdg-utils` for browser opening. These are runtime tools; Bun and Rust are unnecessary.
- Keep the supplied `.sig` file with the AppImage. In-app downloads verify the original Planche signing key before offering the package for installation.

## Record the environment

Include these details in a [bug report](https://github.com/HorebZ/Planche/issues):

- Planche version, AppImage filename and supplied SHA-256 checksum.
- Distribution/version, CPU architecture (`uname -m`), desktop/compositor and version.
- Wayland or X11 (`echo "$XDG_SESSION_TYPE"`), GPU and driver.
- KWallet/GNOME Keyring version and whether its unlock prompt appeared.
- Steps, expected result and actual result. Never include a token, `.env`, keyring export or database containing private project content.

## Test checklist

Use a test project. Restore every card changed during a live test.

- [ ] Open the installed package without any development environment variables. Check light/dark themes, scaling, title bar, resize and close.
- [ ] Sign in through GitHub OAuth: browser opens, device code copies, authorization completes. Close/reopen Planche and confirm the session persists.
- [ ] Cancel a keyring unlock, confirm the app offers retry, then unlock and retry. Existing credentials must remain intact.
- [ ] Repeat with a classic PAT; test optional organization connection with the same GitHub account. Revoke temporary credentials after testing.
- [ ] If testing the CLI, use a build from the same commit and confirm it reads the same saved session.
- [ ] Open a project and repository, navigate by keyboard, use Ctrl+K and Ctrl+Z, open menus/dialogs, add a comment and drag a card. Restore modified content.
- [ ] Disconnect the network, reopen a cached board and queue a reversible change. Reconnect, confirm synchronization, then restore the original state.
- [ ] On Arch, launch with `GDK_BACKEND=wayland` and no `DISPLAY`: `env -u DISPLAY GDK_BACKEND=wayland ./Planche_*.AppImage`. Confirm browser, clipboard and drag/drop still work without XWayland.
- [ ] Download a newer signed version. Confirm the offered format matches the installed package. Close the app, manually replace the AppImage, reopen and check session, preferences, cache and queued actions.
- [ ] Sign out, restart and confirm authentication is required again. The cached board data may remain on disk.

## Troubleshooting

- **Secret Service unavailable:** enable the desktop provider and its default keyring, unlock it and choose Retry. Do not delete a keyring to work around an access refusal.
- **Multiple saved sessions:** resolve duplicate `Planche GitHub session` entries in the keyring manager, preserving the desired one, then retry.
- **Code does not copy:** install `wl-clipboard`/`xclip`, or copy the displayed code manually. Browser opening needs a configured default browser.
- **AppImage cannot mount:** use FUSE 2 or `--appimage-extract-and-run`. Do not run Planche as root.
- **Blank window/crash:** include compositor, GPU/driver and terminal error output after removing private information. Keep native Wayland as the test target; an XWayland workaround does not count as native validation.
- **Update fails verification:** retain the installed version and report it. Do not bypass verification. Manual installation never deletes `~/.local/share/dev.planche.app` or `$XDG_DATA_HOME/dev.planche.app`.

## Validation record

- Candidate: `Planche_0.1.0-alpha.9_x86_64.AppImage` from commit
  `107c1352f6b68f968ffb5a76526834a0ac236b82`. SHA-256:
  `2434d17ac7288c81cebfa2c7b536d04b6a628e8f8eaca06a7173d3239ebbe853`.
- The candidate's signature and x86_64 header were verified. It rendered the sign-in screen
  under Ubuntu 24.04 with Weston 13.0.0 and Arch with Weston 15.0.1, with `DISPLAY` unset.
  These runs used headless Weston and Pixman in emulated x86_64 containers.
- Secret Service: real GNOME Keyring and KWallet tested in disposable Linux sessions for process-to-process persistence, logout, refused unlock and successful recovery without losing the stored session.
- The same candidate opened a visible Planche window under X11 on Ubuntu 24.04
  in an emulated x86_64 container with Xvfb 21.1.12. The Linux release workflow
  now requires this startup check before publishing the package.
  To repeat the startup check on Ubuntu with `dbus-x11`, `xvfb`, `xauth` and `xdotool`
  installed, run `bash scripts/smoke-linux-appimage.sh ./Planche_0.1.0-alpha.9_x86_64.AppImage`.
- Ubuntu GNOME, Kubuntu KDE and Arch/KDE still need interactive tests with
  the desktop's compositor, GPU, browser and clipboard. Live GitHub sign-in
  (including organization authorization) and an upgrade to the next signed AppImage
  are also pending. Use the checklist above and report results in [#82](https://github.com/HorebZ/Planche/issues/82).

References: [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/#linux),
[Tauri AppImage guidance](https://v2.tauri.app/distribute/appimage/).
