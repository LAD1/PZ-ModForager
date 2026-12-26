<div align="center">

# Collection ID Grabber

**Turn Steam Workshop links into Project Zomboid server mod lists.**

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![GUI](https://img.shields.io/badge/GUI-egui-5cbe78)
![Game](https://img.shields.io/badge/Project%20Zomboid-B41%20%7C%20B42-8c96a8)

<img src="docs/screenshot.png" alt="Collection ID Grabber showing Workshop IDs, Mod IDs and tick boxes" width="560">

*Screenshot uses sample data.*

</div>

## Features

- Paste many collection or mod URLs and IDs at once
- Nested collections are expanded, and collection IDs stay out of the list
- Builds the `WorkshopItems=`, `Mods=` and `Map=` values
- Tick boxes for Workshop items with several Mod IDs
- Falls back to the mod page when the API returns no Mod ID
- Optional Build 42 `\` prefix and custom separator
- No Steam API key needed

## Quick start

Install [Rust](https://rustup.rs), then run this in the project folder:

```bash
cargo run --release
```

## How to use

1. Paste URLs or IDs, one per line.
2. Press **Retrieve** or **Ctrl+Enter**.
3. Untick any Mod IDs you don't want.
4. Copy each box into your server's `.ini` file.

## Hidden Workshop items

Steam's public API returns nothing for some items. Add them to `overrides.txt` in the folder you run the app from:

```text
# workshopID=ModID
2844685624=TryhonestyTiles
```

Separate several Mod IDs with commas.

## Limitations

- Mod IDs and map folders come from mod descriptions, so unlisted ones are missed.
- Private collections can't be read.
- Check map order yourself if maps overlap.

---

<sub>Not affiliated with Valve or The Indie Stone.</sub>
