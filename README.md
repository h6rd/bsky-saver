# Bsky Saver

A native Linux client for downloading photos and videos from your Bluesky bookmarks and likes with Material Design 3 interface.

## Features

- Bookmarks and likes as sources, with a cached list that opens instantly
- Filters by media type, sort order, optional date range (by date added)
- Select files by clicking, Shift+click selects a range
- Parallel downloads with cancel, existing files are skipped
- Images, videos (through ffmpeg, HLS) and GIF embeds
- Tokens are refreshed automatically, custom PDS servers are supported

## Install

### From a release

Download `bluesky-saver-<version>-linux-x86_64.tar.gz` from the Releases page, then:

```fish
tar xf bluesky-saver-*-linux-x86_64.tar.gz
cd bluesky-saver-*-linux-x86_64
./install.sh
```

The files go to `~/.local` (binary, desktop entry, icon). Use `PREFIX=/usr/local sudo -E ./install.sh` for a system-wide install and `./install.sh --uninstall` to remove it.

### Build on Arch Linux

```fish
./install.sh
```

Or manually:

```fish
sudo pacman -S --needed base-devel pkgconf rust ffmpeg
cargo build --release
./scripts/install.sh
```

ffmpeg is required only for video downloads.

## First run

1. Bluesky: Settings → Privacy and security → App passwords, create a new one.
2. Enter your handle and the App Password, press Sign in.
3. Choose Bookmarks or Likes and press Load list.
4. Pick a folder and download everything or the selection.

## File names

`YYYYMMDD-HHMMSS_author_postid_number.ext`, where the date is when you bookmarked or liked the post (local time).

## Data

- Session: `~/.local/share/bluesky-saver/session.json` (mode 0600, not encrypted)
- Cache: `~/.local/share/bluesky-saver/archive.sqlite3`
- Preferences: `~/.local/share/bluesky-saver/preferences.json`

## Limitations

- Media of quoted posts is not downloaded
- Dates accept `YYYY-MM-DD` and `DD.MM.YYYY`