# hypad

Glassy Wayland markdown sticky notes for Hyprland.

- translucent layer-shell notes
- markdown rendering with clickable checkboxes
- double-click to edit, `Esc` to save
- drag, resize, delete, and cycle colours from hover controls
- plain markdown files on disk
- CLI/IPC commands for keybinds and scripts

## Install

```sh
git clone https://github.com/phillhood/hypad
cd hypad
cargo build --release
```

Binary: `target/release/hypad`

## Usage

Start the daemon:

```sh
hypad
```

Control it from another shell/keybind:

```sh
hypad new     # create note
hypad list    # list note ids
hypad hide    # hide all notes
hypad show    # show notes
hypad toggle  # hide/show
```

Example Hyprland binds:

```conf
exec-once = hypad
bind = $mod, N, exec, hypad new
bind = $mod, S, exec, hypad toggle
```

## Config

Optional config: `~/.config/hypad/config.toml`

```toml
default_color = "yellow"
default_width = 280
default_height = 220
font = "Inter 12"
text_color = "#16181d"
alpha = 0.5
corner_radius = 14

[palette]
yellow = "#e8c766"
rose = "#e08aa0"
sage = "#9cc7a1"
blue = "#86b8e0"
lilac = "#b39ddb"
slate = "#9aa4b2"
```

## Storage

Notes are markdown files in:

```text
~/.local/share/hypad/notes/
```

Each file has frontmatter for id, geometry, colour, and timestamps.

## Development

```sh
cargo test
cargo build
cargo run
```

## License

MIT
