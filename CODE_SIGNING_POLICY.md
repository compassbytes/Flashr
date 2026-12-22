# Code signing policy

> Status: the application to SignPath Foundation is in preparation. Current releases are not signed yet. The text below applies from the first signed release.

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## Team roles

| Role | Members |
|---|---|
| Committers and reviewers | [@compassbytes](https://github.com/compassbytes) |
| Approvers | [@compassbytes](https://github.com/compassbytes) |

Changes from anyone else are reviewed by a committer before they are merged. All members use multi-factor authentication for GitHub and SignPath.

## What is signed

Only the Flashr program and its Windows installer, built from this repository by [the release workflow](.github/workflows/windows-release.yml) on GitHub-hosted runners. An approver approves every signing request by hand. Files made by others are not signed as Flashr.

## Privacy

See the [privacy policy](PRIVACY.md).

## Report a problem

Do you think a signed file is not genuine or is unsafe? Open an issue in this repository.
