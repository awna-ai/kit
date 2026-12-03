# Changelog

## 0.1.1

- The repository now carries the built JavaScript and declarations in `dist/`, and the `prepare`
  script is gone, so installing the git dependency runs no build and fetches no build tools.
  Version 0.1.0 built on install, and pnpm then fell back to an unpinned `npm install` of the build tools.
- Move to the tag `awna-app-ui-v0.1.1`. The `allowBuilds` entry 0.1.0 needed can be removed.
- No change to the API.

## 0.1.0

- Added typed command calls and structured API errors.
- Added named backend injection slots.
- Added an end-to-end mock hook with required-mock guards.
- Added Tauri command-backed theme storage.
- Added a title bar component and deep drag region attributes.
