# To do

What the review of 0.3.6 found, in the order it's worked through. `[x]` done, `[ ]` open,
`[-]` blocked, with what it needs.

## Getting to the first game

- [x] *Add game*: choose the `.exe`, the name follows, a new prefix and the newest runner are preselected; the rest under *Advanced*
- [x] Download a missing runner from the dialog itself
- [x] Run a setup file from the window, `.iso` included
- [x] An empty library offers three ways: add a game, run a setup file, connect a store
- [x] README and `docs/cli.md` describe what the window really does

## Most useful next

- [x] Update and repair installed store games (against the tools' code and output; not tried with a store account yet)
- [x] Back up and restore save games, per game
- [x] Automatic backups on by default
- [x] Import games from Heroic and Lutris, not only their prefixes
- [x] Explain a failed start: known patterns in the log, with the fix one click away
- [x] Cloud saves for Epic and GOG (built against the tools' source; still to be tried with real accounts)

## Interface

- [x] A shorter sidebar: the settings pages under one entry
- [x] Calmer cards: the runner's name only on hover and in the list
- [x] A more compact toolbar in small windows

## Speed and code

- [x] Only render the cards in view
- [x] Cover paths come with `list_games`, not one call per card
- [x] Split `run_game` into steps that can be tested, then `games.rs` and `stores.rs`
- [x] An end-to-end test with a stand-in runner: add, start, stop
- [x] Renew or remove `docs/rust-test-coverage.md`: removed, `docs/development.md` says how to measure it

## Needs somebody

- [-] Test on a Steam Deck, NVIDIA and GNOME: needs the hardware
- [-] Submit to Flathub: needs the maintainer's account
