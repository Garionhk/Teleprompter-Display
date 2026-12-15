# Teleprompter

A simple teleprompter for Mac and Windows. It shows your script in large text, scrolls
it for you, and can mirror or rotate it to suit your teleprompter glass.

![The teleprompter showing a script](docs/screenshot.png)

- Opens `.txt`, `.srt` and `.md` files
- Flips horizontally and vertically, and rotates to 0°, 90°, 180° or 270°
- Scrolls automatically at a speed you choose, or one line per click
- Shows Chinese and other languages using the fonts on your computer

## Open the app

**Mac:** double-click `Teleprompter.app`, or drag it to Applications first. If macOS blocks
it, go to System Settings → Privacy & Security and click **Open Anyway**.

**Windows (64-bit):** double-click `Teleprompter.exe`. There is nothing to install. If
Windows shows "Windows protected your PC", click **More info**, then **Run anyway**.

These warnings appear because the app is not signed with a paid developer certificate.

## Use it

1. Click **Open**, or drop a script on the window.
2. Set the text size, flip and rotation.
3. Press `Space` to start scrolling, and `Space` again to stop.

The yellow arrow marks the line to read. While scrolling, the control bar hides after two
seconds; move the mouse to bring it back.

| Action | Input |
|---|---|
| Start / stop scrolling | `Space` |
| Next line | Left click on the script, or `↓` |
| Previous line | `↑` |
| Larger / smaller text | `+` / `-` |
| Faster / slower | `→` / `←`, or the slider |
| Move freely | Mouse wheel or trackpad |
| Flip horizontal / vertical | `H` / `V` |
| Rotate 90° clockwise | `R` |
| Fullscreen / leave fullscreen | `F` / `Esc` |
| Open a file | `O` |
| Back to the top | `Home` (`Fn` + `←` on a Mac laptop) |

### Settings

- **Reset size** goes back to the normal text size.
- **Reset orientation** removes flips and rotation.
- **Save settings** makes the app start with the current size, speed, flips and rotation
  next time. Changes you do not save last only until you quit.

### Good to know

- A "line" is a line as it appears on screen. Blank lines are skipped when stepping.
- Subtitle timing in `.srt` files is ignored; scrolling follows the speed setting.
- In `.md` files, headings and bold text are yellow, and comments are hidden.
- Scripts with thousands of different Chinese characters look softer at very large sizes.

## Build it yourself

You need [Rust](https://rustup.rs). To run it straight from the source:

```bash
cargo run --release -- samples/sample.txt
```

**Mac app**, built on a Mac with Apple's command line tools (`xcode-select --install`):

```bash
./build-mac.sh
```

**Windows exe**, built on a Mac with [Homebrew](https://brew.sh). Run the first two
commands once:

```bash
brew install mingw-w64
rustup target add x86_64-pc-windows-gnu
./build-windows.sh
```

On a Windows computer, use `cargo build --release` instead; the program is then
`target\release\teleprompter.exe`.

### Tests

```bash
cargo test
```

Set `TELEPROMPTER_SHOTS` to an existing folder to also save pictures of the window.

### Where things are

| File | What it does |
|---|---|
| `src/script.rs` | Reads `.txt`, `.srt` and `.md` files |
| `src/orientation.rs` | Flips and rotation |
| `src/scroller.rs` | Reading position and scrolling |
| `src/app.rs` | Window, control bar, mouse and keyboard |
| `src/ui_tests.rs` | Tests that drive the whole window |
| `packaging/` | Icon and Mac app details |

## License

Apache License 2.0. See [LICENSE-2.0.txt](LICENSE-2.0.txt).
