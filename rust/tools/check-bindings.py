"""Every binding of the two panel views has a row in brain/BINDINGS.md."""
import pathlib
import re
import sys

rust = pathlib.Path(__file__).resolve().parent.parent
views = rust.parent / "src" / "TaskIsland.App" / "Views"
table = set(re.findall(r"^\| `(\w+)` \|", (rust / "brain" / "BINDINGS.md").read_text(encoding="utf-8"), re.M))
VIEW_ONLY = {"ActualWidth", "IsMouseOver", "IsKeyboardFocusWithin", "ElementName"}

found = set()
for name in ("PanelView.xaml", "TaskRow.xaml"):
    text = (views / name).read_text(encoding="utf-8")
    for path in re.findall(r"\{Binding\s+(?:Path=)?([A-Za-z_][\w.]*)(?=[,}\s])", text):
        if "=" not in path:
            found.add(path.removeprefix("DataContext."))

found -= VIEW_ONLY
missing = sorted(found - table)
print(f"{len(found)} bindings, {len(missing)} missing" + (": " + ", ".join(missing) if missing else ""))
sys.exit(1 if missing else 0)
