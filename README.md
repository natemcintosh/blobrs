# Blobrs

A terminal UI for browsing Azure Blob Storage containers and blobs.

Blobrs supports Linux only. It is not built or tested on macOS or Windows.

## Quick start

You'll need Linux, Rust (Cargo + rustc), [Azure CLI](https://learn.microsoft.com/en-us/cli/azure/install-azure-cli),
and an Azure Storage account.

```bash
git clone https://github.com/natemcintosh/blobrs.git
cd blobrs
cargo install --path . --locked

az login
blobrs
```

Press `a` to enter and save a storage account name, then Enter to connect.
On future launches, choose an account from the saved list with ↑/↓ and Enter.
See [Environment variables](#environment-variables) for optional settings.
Once installed, run `blobrs` from any directory. Make sure Cargo's binary directory
(`~/.cargo/bin`) is on your `PATH`.

## Features

- Browse containers and virtual folders
- Save multiple storage accounts and switch between them
- Pin favorite containers
- Search/filter blobs by name
- Preview files and view blob/folder metadata
- Download files and folders
- Upload local files
- Clone and delete blobs

## Environment variables

| Variable | Required | Purpose |
| --- | --- | --- |
| `AZURE_STORAGE_ACCOUNT` | No | Add this account to the saved account list at startup. Use an account name, not a URL or connection string. |
| `BLOBRS_ICONS` | No | Set to `unicode`, `ascii`, or `minimal` to override automatic icon detection. |

```bash
export AZURE_STORAGE_ACCOUNT="your_storage_account_name"
```

The account is saved automatically, so the variable is optional on later launches.

Credentials come from your Azure CLI login; no storage key or container variable
is needed. The installed binary and `cargo run` do not load `.env` files.

## Storage permissions

Blobrs uses your current Azure CLI login. The signed-in identity needs
**Storage Blob Data Reader** to browse, preview, and download, or
**Storage Blob Data Contributor** to also upload, clone, and delete blobs.
Assign the role at the storage account scope (or above), since Blobrs starts by
listing containers. An Azure management role such as Contributor alone does not
grant blob data access.

## Usage notes

- Storage accounts are saved in `$XDG_CONFIG_HOME/blobrs/config.json`
  (defaulting to `~/.config/blobrs/config.json`). At the storage account root
  (container list), press `a` or Esc to view and switch saved accounts. Press `a`
  in that list to add another account. Enter saves and connects; Esc cancels entry.
  Names must contain 3–24 lowercase letters and numbers. Saving an account does
  not require a connection; credentials continue to come from your Azure CLI login.
- Favorites are saved per storage account in `$XDG_DATA_HOME/blobrs/favorites.json`
  (defaulting to `~/.local/share/blobrs/favorites.json`). Finish searching
  with Enter before pressing `f` to toggle a favorite.
- Favorites appear above other containers, most recently used first. The same
  `favorites.json` records when each favorite was last opened (or favorited), so
  the order is kept between sessions. Other containers stay alphabetical and their
  use is not recorded. Older favorites files are upgraded on the next change;
  earlier Blobrs versions cannot read the upgraded file.
- Press `,` in the container list or file browser to open settings. Timestamps
  can be shown in UTC (the default) or local time; the info popup (`i`) shows the
  time zone abbreviation in effect at that time (e.g. CST or CDT). The choice is
  saved immediately in `config.json` and kept between sessions.
- The file list shows names, file sizes, and last-modified times (UTC by default). Narrow
  panes show just the date or hide that column to leave room for names.
  Folder blob counts (including nested folders) and newest-blob times appear
  when a date/size sort has loaded them. Normal browsing does not scan folders
  for these summaries, since recursive listings can be slow for large folders.
- The preview pane always sits beside the file list and follows the selection.
  Automatic previews limit downloads and displayed rows/lines. Press `p` to
  focus the preview for scrolling, and `p`/Esc to return to the file list. In a
  focused preview, press `f` to download the selected file completely and
  browse all rows/lines. This supports CSV, TSV, JSON, text, and Parquet, including
  Parquet files larger than 16 MB. Use Tab to switch Parquet table/metadata views.
  Parquet downloads are cached in a temporary file, with a small page of rows
  decoded as you scroll. The cache is reused when upgrading to full preview and
  deleted when you select another file or leave the full preview. Other full
  previews hold the downloaded file and parsed contents in memory. A full preview
  lasts only until you return to the file list.
- Uploads use the local filename and never overwrite existing blobs. Uploads
  read the file into memory and run in the background.
- Network operations show activity in the command bar. While an operation runs,
  press Esc or Ctrl-C to cancel, or `q` to quit. Folder operations stop between
  objects, so completed changes are kept and partial completion is reported.
- Upload and download file choosers require a working desktop portal.
- On X11 without a clipboard manager (e.g. XFCE over xrdp), paths copied with
  `y` can be pasted only while blobrs is running.

## Development

Run from the repository with `cargo run --release` or `just run`. To seed the
saved account list from an environment file, copy `.env.example` to `.env`, set
your account name, and use `just run` to load it automatically.

Install [cargo-nextest](https://nexte.st/docs/installation/) and run the tests:

```bash
cargo install cargo-nextest --locked
just test
```

## License

MIT (see `LICENSE`).
