#!/usr/bin/python3
"""KScreen test double, isolated bus only."""
import json
import os
import sys
from pathlib import Path
folder = Path(os.environ["DESK_TEST_DIR"])
assert folder == Path.home() and os.environ["DBUS_SYSTEM_BUS_ADDRESS"] == os.environ["DBUS_SESSION_BUS_ADDRESS"]
state = folder / "monitors.json"
panels = [
    dict(name=name, id=i, connected=True, enabled=True, priority=i,
         pos=dict(x=(i-1)*1920, y=0), scale=1, currentModeId="1",
         modes=[dict(id="1", size=dict(width=1920, height=1080), refreshRate=60)],
         replicationSource=0, vrrPolicy=2, capabilities=2)
    for i, name in enumerate(["LAB-1", "LAB-2"], 1)
]
if state.exists():
    panels = json.loads(state.read_text())
if sys.argv[1:] == ["-j"]:
    print(json.dumps(dict(outputs=panels)))
else:
    for arg in sys.argv[1:]:
        prefix, name, action, value = arg.split(".")
        assert prefix == "output"
        item = next(o for o in panels if o["name"] == name)
        if action == "vrrpolicy":
            item["vrrPolicy"] = ["never", "always", "automatic"].index(value)
        elif action == "position":
            x,y = map(int, value.split(","))
            item["pos"] = dict(x=x,y=y)
        else:
            raise RuntimeError("unexpected output action")
    state.write_text(json.dumps(panels))
