# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

<!-- Not a web page: native Windows desktop app (Rust, egui). The schema has no desktop value;
     web-only tooling (live, generate, detect) does not apply. -->

## Users
Platinum hunters: experienced Steam players who open their library to see how close each game is to 100% achievements.

## Product Purpose
FumeFeat lists the owned Steam games with their completion, and lets the user unlock and lock the achievements of one game. Editing game stats was removed on purpose. A Rust rewrite of gibbed's Steam Achievement Manager.

## Capabilities and Constraints
- Two windows in separate processes: the game picker, and the manager of one game (Steam binds a process to one App ID).
- The picker shows the library as a list or as a grid; the choice is remembered.
- "Platinato" (Italian) / "Completed" (English) means every achievement is unlocked.
- Interface in English (default) and Italian; dark and light theme, following Windows at first.
- One executable, nothing to install beside it. Windows 10/11 64-bit with Steam running.

## Brand Commitments
- Name: FumeFeat. Logo: `assets/logo.png`; the source files are kept out of the repository.
- The user asked for a Motiva Sans look. That font is commercial, so they chose a free similar one, bundled in the executable.

## Product Principles
- Completion is the main information in the library.
- Nothing reaches Steam until the user saves.
