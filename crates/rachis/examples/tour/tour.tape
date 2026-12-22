# The README tour GIF. Record from the repository root with:
#   vhs crates/rachis/examples/tour/tour.tape
# The first build happens hidden, so the recording starts on the opening.

Output docs/tour.gif

Set Shell bash
Set FontSize 15
Set Width 1100
Set Height 640
Set Padding 20
Set Theme "Catppuccin Mocha"
Set TypingSpeed 35ms

Hide
Type "cargo build -q -p rachis --example tour" Enter
Sleep 90s
Type "clear" Enter
Show

Type "cargo run -q -p rachis --example tour" Enter
Sleep 7s
Type " "
Sleep 2s
Type "j"
Sleep 1s
Type "j"
Sleep 1s
Tab
Sleep 500ms
PageDown
Sleep 2s
Tab
Type "4"
Sleep 2s
Type "?"
Sleep 2s
Type "?"
Sleep 500ms
Type "q"
Sleep 1s
