# Working on Réplique

GitHub Issues hold the work. The project board shows progress. Each issue has one owner at a time. The integration agent reviews the result and decides whether to merge it.

## Feature owner

1. Claim a ready issue and record the owner and branch on it. Use the linked branch if one exists. Otherwise branch from current `main` as `agent/<number>-<short-name>`. Use a separate Git worktree for concurrent work.
2. Move the card to **In progress** and remove the ready label. If a dependency blocks progress, link the dependency and apply the blocked label.
3. Keep the change scoped to the issue. Coordinate shared files, especially the desktop and CLI copies of alignment logic. Keep personal movies, real credentials, provider responses, audit files and full subtitles out of Git and public comments.
4. Run relevant tests below and document what changed. For desktop changes, check the normal 560 × 480 window and the small 400 × 420 window. Keep playback in VLC.
5. Open a pull request against `main` with `Closes #<number>`, evidence and limitations. Move the issue to **In review**. Leave merging to the integration agent.

## Integration agent

Check the diff against the issue and reproduce the key behavior independently. Confirm no secrets or unlicensed media are included. Review desktop and CLI parity, existing exports and user data. Request changes if anything is unresolved. Record the decision on the pull request. Merge only after the relevant checks pass, then confirm the linked issue closed and move it to **Done**.

## Checks

```powershell
cargo test --locked --manifest-path cli/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
```

The desktop tests use Windows and isolated fixtures. Do not use a real account for tests. The live provider check stays disabled by default.

For alignment experiments, report the input split, candidate recall, exact displayed precision and recall, multiword results and elapsed time. Compare identical inputs and settings. Separate local two-track timing from download and translation time. Use development films to tune changes and keep whole test films unseen until the final comparison.
