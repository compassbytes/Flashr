# Contributing

Thank you for helping. Small fixes are welcome right away. For a larger change, please open an issue first, so we can agree on it before you spend time.

## Report a problem

Use the problem form under [Issues](https://github.com/compassbytes/Flashr/issues/new/choose). The Flashr version, your system and the exact message help most.

## Change the code

1. Fork the repository and follow [Build](README.md#build) in the README.
2. Make one change per pull request.
3. Check it: `npm run build` for the screens, and `cargo check` in `src-tauri` for the app.
4. Test anything that writes to a stick with a stick you can lose. Say in the pull request on which system you tested.

Good to know:

- Texts in the app are in six languages in `src/i18n.ts`. Add new texts in all six; a rough translation is fine if you say so.
- `npm run demo` builds the screens as one HTML file in `dist-demo`, without writing to a stick.
- Many code comments are in Dutch. English is fine for new ones.

## Add a system or tool to the catalog

The catalog is `src-tauri/catalog.json`. An item needs a download link from the maker itself and an official SHA-256 checksum. We do not add paid software or files hosted by someone else.

## License

Your contribution is published under the GPL-3.0-or-later, like the rest of Flashr.
