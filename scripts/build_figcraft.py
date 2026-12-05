#!/usr/bin/env python3
"""
build_figcraft.py — Generates designs/notch.figcraft from the Notch Rust + GTK4 design system.

Single-Object Morphing Continuity ("Object Permanence"):
  - Unified `Status Morph` COMPONENT_SET (`Bar 1`, `Bar 2`, `Bar 3` inside 16x16):
      `Playing` (3 emerald bars) -> `Converging` (bars pull to center & round) ->
      `DotPaused` (1 blue 7x7 circle) / `DotIdle` (1 slate 7x7 circle) / `DotFocus` / `DotBreak`.
  - Unified `Pill Bar` COMPONENT_SET (`Style=Collapsed|Seamless`) using `Status Morph` + `Pill HUD`.
  - Concentric `Scrubber` thumb bloom (`3x3 r=1.5 op=0` -> `10x10 r=5 op=1` at fill tip).
  - Identity-based `Clipboard Card` (`Layout=Default|BPinned|Empty`) with persistent `Clip Row · A/B/C`
    so `smartAnimate` physically glides pinned rows to the top instead of swapping text.

Pages:
  - Page 1 ("01 · Foundations & Components"): All Foundation COMPONENT & COMPONENT_SET masters + tokens/pills.
  - Page 2 ("02 · Bento HUD"): Expanded Bento HUD Active & Idle composed from Foundation INSTANCEs.
  - Page 3 ("03 · Pomodoro Redesign Concept"): Pomodoro variants & Full Bento HUD Preview.
  - Page 4 ("04 · Motion & Transition Storyboards"):
      Hero Flow H (6x Macro Object Morph Continuity) + Flows A–I (complete playable motion system).
"""

from __future__ import annotations

import json
import subprocess
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "designs" / "notch.figcraft"

# Tokens from src/style.css
CANVAS_BG = "#080A0F"
PROTO_SCREEN_BG = "#090B10"
DESKTOP_BG = "#111622"
SHELL_BG = "#0C0E14F2"
SHELL_BORDER = "#FFFFFF21"
CARD_BG = "#FFFFFF0D"
CARD_BORDER = "#FFFFFF14"
BTN_BG = "#FFFFFF14"
BTN_BORDER = "#FFFFFF1A"
BTN_PRIMARY_BG = "#F59E0B3D"
BTN_PRIMARY_BORDER = "#F59E0B7A"
BTN_PRIMARY_TEXT = "#FCD34D"
BTN_BREAK_BG = "#2DD4BF33"
BTN_BREAK_BORDER = "#2DD4BF73"
BTN_BREAK_TEXT = "#5EEAD4"
BTN_AUTO_OFF_BG = "#FFFFFF0D"
BTN_AUTO_OFF_BORDER = "#FFFFFF14"
BTN_AUTO_OFF_TEXT = "#9CA3AF"
BTN_AUTO_ON_BG = "#34D39933"
BTN_AUTO_ON_BORDER = "#34D39973"
BTN_AUTO_ON_TEXT = "#6EE7B7"
BTN_UNDO_BG = "#F59E0B38"
BTN_UNDO_BORDER = "#F59E0B73"
BTN_UNDO_TEXT = "#FCD34D"
SHELL_HOVER_BORDER = "#FFFFFF3D"
SHELL_PINNED_BORDER = "#F59E0B6B"
FOCUS_RING_BORDER = "#FCD34DC7"
HUD_VOL_COLOR = "#34D399"
HUD_MUTED_COLOR = "#9CA3AF"
HUD_BRIGHT_COLOR = "#FABF24"
HUD_CAPS_COLOR = "#60A5FA"
HUD_CAPS_TEXT = "#93C5FD"
CLIP_COPIED_BG = "#34D3991A"
CLIP_COPIED_BORDER = "#34D39959"
CLIP_ITEM_BG = "#FFFFFF0A"
CLIP_ITEM_BORDER = "#FFFFFF0F"
CLIP_ITEM_PINNED_BG = "#F59E0B0F"
CLIP_ITEM_PINNED_BORDER = "#F59E0B38"
CLIP_PIN_ACTIVE_BG = "#F59E0B38"
CLIP_PIN_ACTIVE_BORDER = "#F59E0B73"
CLIP_PIN_MUTED_TEXT = "#9CA3AF73"

TEXT_PRIMARY = "#F3F4F6"
TEXT_BRIGHT = "#F9FAFB"
TEXT_MUTED = "#9CA3AF"
TEXT_DIM = "#6B7280"

DOT_IDLE = "#64748B"
DOT_MINT = "#34D399"
DOT_CONVERGING = "#4CB7CB"
DOT_RUNNING = "#F59E0B"
DOT_PAUSED = "#60A5FA"
DOT_FINISHED = "#EF4444"
DOT_BREAK = "#2DD4BF"

SPRING_360 = {"customSpring": {"mass": 1.0, "stiffness": 280.0, "damping": 26.0}}

# Single-object Status Morph geometry (16x16 coordinate space)
# Each tuple per Bar: (x, y, w, h, cornerRadius, opacity, fill)
STATUS_MORPH_STATES: dict[str, tuple[tuple[float, float, float, float, float, float, str], ...]] = {
    "Playing": (
        (1.5, 4.0, 3.0, 8.0, 1.5, 1.0, DOT_MINT),
        (6.5, 1.5, 3.0, 13.0, 1.5, 1.0, DOT_MINT),
        (11.5, 5.0, 3.0, 6.0, 1.5, 1.0, DOT_MINT),
    ),
    "Converging": (
        (4.5, 4.5, 4.0, 7.0, 2.0, 0.75, DOT_CONVERGING),
        (5.5, 3.5, 5.0, 9.0, 2.5, 1.0, DOT_CONVERGING),
        (7.5, 5.0, 4.0, 6.0, 2.0, 0.75, DOT_CONVERGING),
    ),
    "DotPaused": (
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_PAUSED),
        (4.5, 4.5, 7.0, 7.0, 3.5, 1.0, DOT_PAUSED),
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_PAUSED),
    ),
    "DotIdle": (
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_IDLE),
        (4.5, 4.5, 7.0, 7.0, 3.5, 1.0, DOT_IDLE),
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_IDLE),
    ),
    "DotFocus": (
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_RUNNING),
        (4.5, 4.5, 7.0, 7.0, 3.5, 1.0, DOT_RUNNING),
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_RUNNING),
    ),
    "DotBreak": (
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_BREAK),
        (4.5, 4.5, 7.0, 7.0, 3.5, 1.0, DOT_BREAK),
        (4.5, 4.5, 7.0, 7.0, 3.5, 0.0, DOT_BREAK),
    ),
}


@dataclass
class Foundation:
    """IDs of all Foundation COMPONENT and COMPONENT_SET masters on Page 1."""

    swatch: int
    status_morph: int
    button: int
    pill_timer_badge: int
    system_hud_bar: int
    pill_bar: int
    media_clear_pill: int
    scrubber: int
    media_card: int
    pomodoro_bar: int
    pomodoro_card: int
    clip_key_hint: int
    clip_pin_toggle: int
    clipboard_row: int
    clipboard_card: int
    battery_glyph: int
    wifi_glyph: int
    bluetooth_glyph: int
    system_cluster: int
    system_host: int
    tray_button: int
    tray_overflow: int
    system_popover: int
    clipboard_header: int
    system_hud_status: int
    top_bar: int


class FigCraft:
    def __init__(self) -> None:
        self.proc = subprocess.Popen(
            [
                "figcraft-cli",
                "mcp",
                "--headless",
                "--automation-read-root",
                str(ROOT),
                "--automation-write-root",
                str(ROOT),
            ],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self._id = 0
        self._initialize()

    def _send(self, method: str, params: dict | None = None) -> dict:
        self._id += 1
        payload = {"jsonrpc": "2.0", "id": self._id, "method": method, "params": params or {}}
        assert self.proc.stdin and self.proc.stdout
        self.proc.stdin.write(json.dumps(payload) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        if not line:
            err = self.proc.stderr.read() if self.proc.stderr else ""
            raise RuntimeError(f"FigCraft MCP exited: {err}")
        result = json.loads(line)
        if "error" in result:
            raise RuntimeError(f"MCP error in {method}: {result['error']}")
        return result.get("result", {})

    def _notify(self, method: str, params: dict | None = None) -> None:
        assert self.proc.stdin
        self.proc.stdin.write(
            json.dumps({"jsonrpc": "2.0", "method": method, "params": params or {}}) + "\n"
        )
        self.proc.stdin.flush()

    def _initialize(self) -> None:
        self._send(
            "initialize",
            {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "notch-gtk4-figcraft", "version": "4.0"},
            },
        )
        self._notify("notifications/initialized")

    def tool(self, name: str, args: dict) -> dict | list | str | None:
        result = self._send("tools/call", {"name": name, "arguments": args})
        content = result.get("content", [])
        parsed = None
        if content and content[0].get("type") == "text":
            text = content[0]["text"]
            try:
                parsed = json.loads(text)
            except json.JSONDecodeError:
                parsed = text
        if result.get("isError"):
            raise RuntimeError(f"{name} failed: {parsed or result}")
        return parsed

    def command(self, command: str, params: dict | None = None) -> dict:
        return self.tool("run_command", {"command": command, "params": params or {}})

    def node(
        self,
        type_name: str,
        parent: int | None = None,
        name: str | None = None,
        x: float | None = None,
        y: float | None = None,
        width: float | None = None,
        height: float | None = None,
        text: str | None = None,
        path: str | None = None,
        closed: bool | None = None,
        props: dict | None = None,
    ) -> int:
        args: dict = {"type": type_name}
        for key, value in (
            ("parent", parent),
            ("name", name),
            ("x", x),
            ("y", y),
            ("width", width),
            ("height", height),
            ("text", text),
            ("path", path),
            ("closed", closed),
            ("props", props),
        ):
            if value is not None:
                args[key] = value
        res = self.tool("create_node", args)
        if not isinstance(res, dict) or "id" not in res:
            raise RuntimeError(f"create_node returned {res!r}")
        return int(res["id"])

    def set_props(self, ids: int | list[int], props: dict) -> dict:
        id_list = [ids] if isinstance(ids, int) else ids
        return self.tool("set_properties", {"ids": id_list, "props": props})

    def get_node(self, node_id: int) -> dict:
        res = self.tool("get_node", {"id": node_id})
        if not isinstance(res, dict):
            raise RuntimeError(f"get_node({node_id}) returned {res!r}")
        return res

    def children_by_name(self, node_id: int) -> dict[str, dict]:
        node = self.get_node(node_id)
        return {ch["name"]: ch for ch in node.get("children", [])}

    def instantiate(
        self,
        component_id: int,
        parent: int,
        x: float,
        y: float,
        *,
        name: str | None = None,
        variant: dict[str, str] | None = None,
        props: dict | None = None,
    ) -> int:
        res = self.command(
            "instance.create",
            {"component": component_id, "parent": parent, "x": x, "y": y},
        )
        inst_id = int(res["id"])
        if variant:
            self.set_variant(inst_id, variant)
        merged = dict(props or {})
        if name is not None:
            merged["name"] = name
        if merged:
            self.set_props(inst_id, merged)
        return inst_id

    def set_variant(self, inst_id: int, properties: dict[str, str]) -> dict:
        return self.command(
            "instance.setProperties",
            {"ids": [inst_id], "properties": properties},
        )

    def combine_variants(self, comp_ids: list[int], name: str) -> int:
        res = self.command("component.combineVariants", {"ids": comp_ids})
        set_id = int(res["id"])
        self.set_props(set_id, {"name": name})
        return set_id

    def flow_add(self, start: int, name: str) -> dict:
        return self.command("proto.flow.add", {"start": start, "name": name})

    def interact(
        self,
        node_id: int,
        trigger: dict,
        dest: int,
        duration_ms: int,
        easing: str | dict = "easeOut",
    ) -> dict:
        return self.command(
            "proto.interaction.add",
            {
                "id": node_id,
                "trigger": trigger,
                "action": {"type": "navigate", "dest": dest},
                "transition": {"type": "smartAnimate"},
                "durationMs": duration_ms,
                "easing": easing,
            },
        )

    def save(self) -> None:
        OUT.parent.mkdir(parents=True, exist_ok=True)
        self.tool("save_file", {"path": str(OUT)})

    def close(self) -> None:
        try:
            self.proc.terminate()
            self.proc.wait(timeout=3)
        except Exception:
            self.proc.kill()


# ==============================================================================
# Foundation Component Builders (Page 1)
# ==============================================================================

def _build_status_morph_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """Unified 16x16 single-object morphing icon (`Bar 1`, `Bar 2`, `Bar 3`) with scale constraints."""
    comp_ids: list[int] = []
    for idx, (state_name, bars) in enumerate(STATUS_MORPH_STATES.items()):
        c = fc.node(
            "component",
            parent=parent,
            name=f"State={state_name}",
            x=x + idx * 36,
            y=y,
            width=16,
            height=16,
            props={"fill": "#00000000"},
        )
        for bi, (bx, by, bw, bh, br, bop, bfill) in enumerate(bars):
            fc.node(
                "frame",
                parent=c,
                name=f"Bar {bi + 1}",
                x=bx,
                y=by,
                width=bw,
                height=bh,
                props={
                    "fill": bfill,
                    "cornerRadius": br,
                    "opacity": bop,
                    "constraints": {"horizontal": "scale", "vertical": "scale"},
                },
            )
        comp_ids.append(c)
    return fc.combine_variants(comp_ids, "Status Morph")


def _build_button_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    variants = [
        ("Default", BTN_BG, BTN_BORDER, TEXT_PRIMARY),
        ("Primary", BTN_PRIMARY_BG, BTN_PRIMARY_BORDER, BTN_PRIMARY_TEXT),
        ("Break", BTN_BREAK_BG, BTN_BREAK_BORDER, BTN_BREAK_TEXT),
        ("AutoOff", BTN_AUTO_OFF_BG, BTN_AUTO_OFF_BORDER, BTN_AUTO_OFF_TEXT),
        ("AutoOn", BTN_AUTO_ON_BG, BTN_AUTO_ON_BORDER, BTN_AUTO_ON_TEXT),
        ("Undo", BTN_UNDO_BG, BTN_UNDO_BORDER, BTN_UNDO_TEXT),
        ("Ghost", "#00000000", "#00000000", TEXT_MUTED),
    ]
    comp_ids: list[int] = []
    for idx, (v_name, bg, border, tc) in enumerate(variants):
        c = fc.node(
            "component",
            parent=parent,
            name=f"Style={v_name}",
            x=x + idx * 92,
            y=y,
            width=80,
            height=24,
            props={
                "fill": bg,
                "stroke": border,
                "strokeWeight": 1,
                "cornerRadius": 8,
                "layout": "horizontal",
                "mainAlign": "center",
                "crossAlign": "center",
            },
        )
        fc.node(
            "text",
            parent=c,
            name="Label",
            width=80,
            height=14,
            text="Button",
            props={
                "fill": tc,
                "fontSize": 11,
                "fontWeight": 600,
                "textAlign": "center",
                "sizingH": "fill",
            },
        )
        comp_ids.append(c)
    return fc.combine_variants(comp_ids, "Button")


def _build_system_hud_bar_component(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """Transient System HUD Strip (`Mode=Bar | Muted | Bright | CapsOn | CapsOff | MicMuted | MicLive`) with 18×18 vector icons."""
    # (mode_name, bar_op, toggle_op, speaker_op, waves_op, slash_op, sun_op, caps_op, mic_op, switch_right, accent, text_accent, track_fill, track_stroke, badge_fill, badge_stroke, label_text, badge_text, fill_w)
    variants = [
        ("Bar", 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, False, HUD_VOL_COLOR, TEXT_PRIMARY, "#FFFFFF14", "#FFFFFF2E", "#FFFFFF0F", "#FFFFFF2E", "", "72%", 92.0),
        ("Muted", 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, False, HUD_MUTED_COLOR, HUD_MUTED_COLOR, "#FFFFFF14", "#FFFFFF2E", "#FFFFFF0F", "#FFFFFF2E", "", "Muted", 0.0),
        ("Bright", 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, False, HUD_BRIGHT_COLOR, TEXT_PRIMARY, "#FFFFFF14", "#FFFFFF2E", "#FFFFFF0F", "#FFFFFF2E", "", "80%", 102.0),
        ("CapsOn", 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, True, HUD_CAPS_TEXT, HUD_CAPS_TEXT, "#60A5FA40", "#60A5FA99", "#60A5FA2E", "#60A5FA88", "Caps Lock", "ON", 92.0),
        ("CapsOff", 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, False, HUD_MUTED_COLOR, HUD_MUTED_COLOR, "#FFFFFF14", "#FFFFFF2E", "#FFFFFF0F", "#FFFFFF2E", "Caps Lock", "OFF", 92.0),
        ("MicMuted", 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, False, "#EF4444", "#FCA5A5", "#EF444440", "#EF444499", "#EF44442E", "#EF444488", "Mic", "MUTED", 92.0),
        ("MicLive", 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, True, HUD_VOL_COLOR, "#6EE7B7", "#34D39940", "#34D39999", "#34D3992E", "#34D39988", "Mic", "LIVE", 92.0),
    ]
    comp_ids: list[int] = []
    for idx, (
        mode_name,
        bar_op,
        toggle_op,
        speaker_op,
        waves_op,
        slash_op,
        sun_op,
        caps_op,
        mic_op,
        switch_right,
        accent,
        text_accent,
        track_fill,
        track_stroke,
        badge_fill,
        badge_stroke,
        label_text,
        badge_text,
        fill_w,
    ) in enumerate(variants):
        hud = fc.node(
            "component",
            parent=parent,
            name=f"Mode={mode_name}",
            x=x,
            y=y + idx * 44,
            width=224,
            height=34,
            props={"fill": "#00000000"},
        )
        # 18×18 Vector Icon Frame (Volume Speaker / Muted / Brightness Sun)
        icon_frame = fc.node(
            "frame",
            parent=hud,
            name="HUD Vector Icon",
            x=14,
            y=8,
            width=18,
            height=18,
            props={
                "fill": "#00000000",
                "opacity": bar_op,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        # Speaker cone + waves (18×18 coordinate space)
        fc.node(
            "vector",
            parent=icon_frame,
            name="Speaker Cone",
            x=0,
            y=0,
            path="M2.2 6.8 L5.0 6.8 L8.8 3.6 L8.8 14.4 L5.0 11.2 L2.2 11.2 Z",
            closed=True,
            props={
                "fill": accent if speaker_op > 0 else HUD_VOL_COLOR,
                "stroke": accent if speaker_op > 0 else HUD_VOL_COLOR,
                "strokeWeight": 1.1,
                "strokeJoin": "round",
                "opacity": speaker_op,
            },
        )
        for wi, (w_name, w_path) in enumerate(
            [
                ("Speaker Wave 1", "M11.2 7.0 C12.0 8.0 12.0 10.0 11.2 11.0"),
                ("Speaker Wave 2", "M13.0 5.4 C14.3 7.2 14.3 10.8 13.0 12.6"),
                ("Speaker Wave 3", "M14.7 3.8 C16.5 6.4 16.5 11.6 14.7 14.2"),
            ]
        ):
            fc.node(
                "vector",
                parent=icon_frame,
                name=w_name,
                x=0,
                y=0,
                path=w_path,
                closed=False,
                props={
                    "fill": "#00000000",
                    "stroke": accent,
                    "strokeWeight": 1.3,
                    "strokeCap": "round",
                    "opacity": waves_op,
                },
            )
        fc.node(
            "vector",
            parent=icon_frame,
            name="Speaker Mute Slash",
            x=0,
            y=0,
            path="M11.5 6.2 L16.2 11.8 M16.2 6.2 L11.5 11.8",
            closed=False,
            props={
                "fill": "#00000000",
                "stroke": HUD_MUTED_COLOR,
                "strokeWeight": 1.4,
                "strokeCap": "round",
                "opacity": slash_op,
            },
        )
        # Brightness Sun disc + 8 rays (18×18 coordinate space)
        fc.node(
            "ellipse",
            parent=icon_frame,
            name="Sun Disc",
            x=5.6,
            y=5.6,
            width=6.8,
            height=6.8,
            props={
                "fill": HUD_BRIGHT_COLOR,
                "opacity": sun_op,
            },
        )
        fc.node(
            "vector",
            parent=icon_frame,
            name="Sun Rays",
            x=0,
            y=0,
            path="M9 1.6 L9 3.5 M9 14.5 L9 16.4 M1.6 9 L3.5 9 M14.5 9 L16.4 9 M3.8 3.8 L5.1 5.1 M14.2 3.8 L12.9 5.1 M3.8 14.2 L5.1 12.9 M14.2 14.2 L12.9 12.9",
            closed=False,
            props={
                "fill": "#00000000",
                "stroke": HUD_BRIGHT_COLOR,
                "strokeWeight": 1.3,
                "strokeCap": "round",
                "opacity": sun_op,
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="HUD Track",
            x=40,
            y=14,
            width=128,
            height=6,
            props={
                "fill": "#FFFFFF24",
                "cornerRadius": 999,
                "opacity": bar_op,
                "constraints": {"horizontal": "left_right", "vertical": "center"},
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="HUD Fill",
            x=40,
            y=14,
            width=max(2.0, fill_w),
            height=6,
            props={
                "fill": accent,
                "cornerRadius": 999,
                "opacity": bar_op if fill_w > 0.0 else 0.0,
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="Caps Keycap",
            x=14,
            y=8,
            width=18,
            height=18,
            props={
                "fill": badge_fill,
                "stroke": badge_stroke,
                "strokeWeight": 1,
                "cornerRadius": 5,
                "opacity": toggle_op,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        fc.node(
            "text",
            parent=hud,
            name="Caps Arrow",
            x=14,
            y=9,
            width=18,
            height=16,
            text="⇪",
            props={
                "fill": text_accent,
                "fontSize": 11,
                "fontWeight": 700,
                "textAlign": "center",
                "opacity": caps_op,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="Mic Capsule",
            x=21,
            y=10,
            width=4,
            height=8,
            props={
                "fill": text_accent,
                "cornerRadius": 2,
                "opacity": mic_op,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="Mic Cradle",
            x=19,
            y=14,
            width=8,
            height=6,
            props={
                "fill": "#00000000",
                "stroke": text_accent,
                "strokeWeight": 1.2,
                "cornerRadius": 4,
                "opacity": mic_op,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="Mic Base",
            x=21,
            y=22,
            width=4,
            height=1.5,
            props={
                "fill": text_accent,
                "cornerRadius": 1,
                "opacity": mic_op,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="Mic Mute Bar",
            x=17,
            y=16,
            width=12,
            height=2,
            props={
                "fill": "#FCA5A5",
                "cornerRadius": 1,
                "opacity": 1.0 if mode_name == "MicMuted" else 0.0,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        fc.node(
            "text",
            parent=hud,
            name="Caps Label",
            x=40,
            y=9,
            width=78,
            height=16,
            text=label_text,
            props={
                "fill": TEXT_PRIMARY,
                "fontSize": 12,
                "fontWeight": 600,
                "opacity": toggle_op,
                "constraints": {"horizontal": "left", "vertical": "center"},
            },
        )
        fc.node(
            "frame",
            parent=hud,
            name="Caps Switch Track",
            x=122,
            y=8,
            width=38,
            height=18,
            props={
                "fill": track_fill,
                "stroke": track_stroke,
                "strokeWeight": 1,
                "cornerRadius": 9,
                "opacity": toggle_op,
                "constraints": {"horizontal": "right", "vertical": "center"},
            },
        )
        fc.node(
            "ellipse",
            parent=hud,
            name="Caps Switch Thumb",
            x=145 if switch_right else 125,
            y=11,
            width=12,
            height=12,
            props={
                "fill": text_accent if mode_name != "MicMuted" else accent,
                "opacity": toggle_op,
                "constraints": {"horizontal": "right", "vertical": "center"},
            },
        )
        fc.node(
            "text",
            parent=hud,
            name="HUD Percent",
            x=166,
            y=9,
            width=44,
            height=16,
            text=badge_text,
            props={
                "fill": text_accent,
                "fontSize": 10.5 if mode_name.startswith("Mic") else 11,
                "fontWeight": 700,
                "textAlign": "right",
                "constraints": {"horizontal": "right", "vertical": "center"},
            },
        )
        comp_ids.append(hud)
    return fc.combine_variants(comp_ids, "System HUD Bar")


def _build_pill_bar_set(
    fc: FigCraft,
    parent: int,
    x: float,
    y: float,
    status_morph_set: int,
    badge_comp: int,
    hud_comp: int,
) -> int:
    """Unified Pill Bar (`Style=Collapsed|Seamless`) with one persistent `Status Morph` layer."""
    specs = [
        ("Collapsed", True),
        ("Seamless", False),
    ]
    comp_ids: list[int] = []
    for idx, (style_name, has_capsule) in enumerate(specs):
        props = (
            {
                "fill": SHELL_BG,
                "stroke": SHELL_BORDER,
                "strokeWeight": 1,
                "cornerRadius": 17,
            }
            if has_capsule
            else {"fill": "#00000000"}
        )
        c = fc.node(
            "component",
            parent=parent,
            name=f"Style={style_name}",
            x=x,
            y=y + idx * 48,
            width=224,
            height=34,
            props=props,
        )
        fc.instantiate(
            status_morph_set,
            c,
            14,
            9,
            name="Status Morph",
            variant={"State": "Playing"},
        )
        fc.node(
            "text",
            parent=c,
            name="Pill Title",
            x=38,
            y=9,
            width=224 - 38 - 58,
            height=16,
            text="♪ Midnight City",
            props={
                "fill": TEXT_PRIMARY,
                "fontSize": 12,
                "fontWeight": 600,
                "constraints": {"horizontal": "left_right", "vertical": "top"},
            },
        )
        fc.instantiate(
            badge_comp,
            c,
            224 - 50 - 54 - 8,
            7,
            name="Pill Timer Badge",
            props={
                "opacity": 0.0,
                "constraints": {"horizontal": "right", "vertical": "top"},
            },
        )
        fc.node(
            "text",
            parent=c,
            name="Pill Clock",
            x=224 - 50,
            y=9,
            width=36,
            height=16,
            text="20:03",
            props={
                "fill": TEXT_MUTED,
                "fontSize": 12,
                "fontWeight": 600,
                "textAlign": "right",
                "constraints": {"horizontal": "right", "vertical": "top"},
            },
        )
        fc.instantiate(
            hud_comp,
            c,
            0,
            0,
            name="Pill HUD",
            variant={"Mode": "Bar"},
            props={
                "opacity": 0.0,
                "constraints": {"horizontal": "left_right", "vertical": "top"},
            },
        )
        comp_ids.append(c)
    return fc.combine_variants(comp_ids, "Pill Bar")


def _build_scrubber_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """Scrubber with concentric thumb bloom (`3x3 op=0` -> `10x10 op=1` at fill tip) + scale constraints."""
    comp_ids: list[int] = []
    for idx, (state_name, hover) in enumerate([("Default", False), ("Hover", True)]):
        c = fc.node(
            "component",
            parent=parent,
            name=f"State={state_name}",
            x=x,
            y=y + idx * 46,
            width=176,
            height=34,
            props={"fill": "#00000000"},
        )
        track_h = 5.0 if hover else 3.0
        track_y = 11.5 if hover else 12.5
        track_r = 2.5 if hover else 1.5
        thumb_d = 10.0 if hover else 3.0
        thumb_x = 78.0 - thumb_d / 2.0
        thumb_y = 14.0 - thumb_d / 2.0
        scale_c = {"horizontal": "scale", "vertical": "scale"}
        fc.node(
            "frame",
            parent=c,
            name="Scrubber Track",
            x=0,
            y=track_y,
            width=176,
            height=track_h,
            props={
                "fill": "#FFFFFF3D" if hover else "#FFFFFF29",
                "cornerRadius": track_r,
                "constraints": scale_c,
            },
        )
        fc.node(
            "frame",
            parent=c,
            name="Scrubber Fill",
            x=0,
            y=track_y,
            width=78,
            height=track_h,
            props={
                "fill": DOT_MINT,
                "cornerRadius": track_r,
                "constraints": scale_c,
            },
        )
        fc.node(
            "ellipse",
            parent=c,
            name="Scrubber Thumb",
            x=thumb_x,
            y=thumb_y,
            width=thumb_d,
            height=thumb_d,
            props={
                "fill": TEXT_BRIGHT,
                "opacity": 1.0 if hover else 0.0,
                "constraints": scale_c,
            },
        )
        fc.node(
            "text",
            parent=c,
            name="Pos Time",
            x=0,
            y=20,
            width=60,
            height=12,
            text="01:42",
            props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 600, "constraints": scale_c},
        )
        fc.node(
            "text",
            parent=c,
            name="Dur Time",
            x=116,
            y=20,
            width=60,
            height=12,
            text="03:54",
            props={
                "fill": TEXT_MUTED,
                "fontSize": 10,
                "fontWeight": 600,
                "textAlign": "right",
                "constraints": scale_c,
            },
        )
        fc.node(
            "frame",
            parent=c,
            name="Scrubber Hit Target",
            x=0,
            y=0,
            width=176,
            height=28,
            props={"fill": "#00000000", "constraints": scale_c},
        )
        comp_ids.append(c)
    return fc.combine_variants(comp_ids, "Scrubber")


def _build_media_card_component(
    fc: FigCraft,
    parent: int,
    x: float,
    y: float,
    clear_pill_comp: int,
    status_morph_set: int,
    scrubber_set: int,
    button_set: int,
) -> int:
    card = fc.node(
        "component",
        parent=parent,
        name="Media Card",
        x=x,
        y=y,
        width=196,
        height=176,
        props={
            "fill": "#34D3990F",
            "stroke": "#34D39959",
            "strokeWeight": 1,
            "cornerRadius": 14,
        },
    )
    fc.node(
        "text",
        parent=card,
        name="Media Label",
        x=10,
        y=10,
        width=68,
        height=12,
        text="MEDIA",
        props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700},
    )
    fc.instantiate(clear_pill_comp, card, 96, 8, name="Media Clear Pill")
    fc.instantiate(
        status_morph_set,
        card,
        170,
        9,
        name="Media Status",
        variant={"State": "Playing"},
    )

    art = fc.node(
        "frame",
        parent=card,
        name="Album Art",
        x=10,
        y=38,
        width=44,
        height=44,
        props={
            "fill": "#1E293B",
            "stroke": "#FFFFFF1A",
            "strokeWeight": 1,
            "cornerRadius": 10,
        },
    )
    fc.node(
        "frame",
        parent=art,
        name="Album Art Accent",
        x=7,
        y=7,
        width=30,
        height=30,
        props={"fill": "#34D39924", "cornerRadius": 6},
    )
    fc.node(
        "ellipse",
        parent=art,
        name="Album Art Disc",
        x=13,
        y=13,
        width=18,
        height=18,
        props={"fill": "#00000000", "stroke": DOT_MINT, "strokeWeight": 1.3},
    )
    fc.node(
        "ellipse",
        parent=art,
        name="Album Art Spindle",
        x=20,
        y=20,
        width=4,
        height=4,
        props={"fill": DOT_MINT},
    )

    # Centered Empty Media layer (cross-morphs 1.0 - media_ui_opacity, 0px layout shift)
    empty_media = fc.node(
        "frame",
        parent=card,
        name="Empty Media",
        x=14,
        y=28,
        width=168,
        height=136,
        props={"fill": "#00000000", "opacity": 0.0},
    )
    emblem = fc.node(
        "frame",
        parent=empty_media,
        name="Empty Media Emblem",
        x=62,
        y=16,
        width=44,
        height=44,
        props={"fill": "#00000000"},
    )
    fc.node(
        "ellipse",
        parent=emblem,
        name="Empty Outer Disc",
        x=0,
        y=0,
        width=44,
        height=44,
        props={"fill": "#FFFFFF08", "stroke": "#FFFFFF1F", "strokeWeight": 1},
    )
    fc.node(
        "ellipse",
        parent=emblem,
        name="Empty Inner Ring",
        x=7,
        y=7,
        width=30,
        height=30,
        props={"fill": "#00000000", "stroke": "#94A3B838", "strokeWeight": 1},
    )
    for bx, by, bh, bop in [
        (16.0, 17.0, 10.0, 0.78),
        (20.75, 14.0, 16.0, 0.92),
        (25.5, 18.5, 7.0, 0.78),
    ]:
        fc.node(
            "frame",
            parent=emblem,
            name=f"Empty Wave {bx}",
            x=bx,
            y=by,
            width=2.5,
            height=bh,
            props={"fill": "#94A3B8", "cornerRadius": 1.25, "opacity": bop},
        )
    fc.node(
        "text",
        parent=empty_media,
        name="Empty Media Title",
        x=0,
        y=68,
        width=168,
        height=16,
        text="No active player",
        props={"fill": "#E5E7EB", "fontSize": 12, "fontWeight": 600, "textAlign": "center"},
    )
    fc.node(
        "text",
        parent=empty_media,
        name="Empty Media Subtitle",
        x=0,
        y=86,
        width=168,
        height=14,
        text="Waiting for player",
        props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 500, "textAlign": "center"},
    )

    fc.node(
        "text",
        parent=card,
        name="Track Title",
        x=62,
        y=41,
        width=124,
        height=18,
        text="Midnight City",
        props={"fill": TEXT_BRIGHT, "fontSize": 13, "fontWeight": 700},
    )
    fc.node(
        "text",
        parent=card,
        name="Track Artist",
        x=62,
        y=61,
        width=124,
        height=14,
        text="M83",
        props={"fill": TEXT_MUTED, "fontSize": 11},
    )

    fc.instantiate(scrubber_set, card, 10, 98, name="Scrubber")

    for btn_name, bx, glyph in [
        ("Btn Prev", 10, "⏮"),
        ("Btn PlayPause", 71, "⏸"),
        ("Btn Next", 132, "⏭"),
    ]:
        b_id = fc.instantiate(
            button_set,
            card,
            bx,
            142,
            name=btn_name,
            props={"width": 54, "height": 24},
        )
        fc.set_props(fc.children_by_name(b_id)["Label"]["id"], {"characters": glyph})

    return card


def _build_pomodoro_bar_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """Linear capsule Pomodoro Progress Bar (`Level=Full | Active | Ending | Morph | Break | BreakActive | Finished`)."""
    # (level_name, fill_w, tip_x, fill_opacity, fill_color, tip_color)
    levels = [
        ("Full", 160.0, 155.7, 1.0, DOT_RUNNING, "#FACA79"),
        ("Active", 93.0, 93.0, 1.0, DOT_RUNNING, "#FACA79"),
        ("Ending", 7.0, 4.3, 1.0, DOT_RUNNING, "#FACA79"),
        ("Morph", 80.0, 80.0, 1.0, "#7FBCA8", "#B9DACF"),
        ("Break", 160.0, 155.7, 1.0, DOT_BREAK, "#8CE7DC"),
        ("BreakActive", 137.6, 137.6, 1.0, DOT_BREAK, "#8CE7DC"),
        ("Finished", 7.0, 4.3, 0.0, DOT_FINISHED, "#F79E9E"),
    ]
    comp_ids: list[int] = []
    for idx, (lvl_name, fill_w, tip_x, fill_op, fill_c, tip_c) in enumerate(levels):
        c = fc.node(
            "component",
            parent=parent,
            name=f"Level={lvl_name}",
            x=x,
            y=y + idx * 18,
            width=160,
            height=12,
            props={"fill": "#00000000", "clip": True},
        )
        fc.node(
            "frame",
            parent=c,
            name="Bar Track",
            x=0,
            y=2.5,
            width=160,
            height=7,
            props={"fill": "#FFFFFF1C", "cornerRadius": 3.5},
        )
        fc.node(
            "frame",
            parent=c,
            name="Bar Fill",
            x=0,
            y=2.5,
            width=fill_w,
            height=7,
            props={"fill": fill_c, "cornerRadius": 3.5, "opacity": 0.95 * fill_op},
        )
        fc.node(
            "ellipse",
            parent=c,
            name="Bar Tip Halo",
            x=round(tip_x - 5.8, 1),
            y=0.2,
            width=11.6,
            height=11.6,
            props={"fill": tip_c, "opacity": 0.22 * fill_op},
        )
        fc.node(
            "ellipse",
            parent=c,
            name="Bar Tip",
            x=round(tip_x - 4.3, 1),
            y=1.7,
            width=8.6,
            height=8.6,
            props={"fill": tip_c, "opacity": 0.98 * fill_op},
        )
        fc.node(
            "frame",
            parent=c,
            name="Bar Hit Target",
            x=0,
            y=0,
            width=160,
            height=12,
            props={"fill": "#00000000"},
        )
        comp_ids.append(c)
    return fc.combine_variants(comp_ids, "Pomodoro Bar")


def _build_pomodoro_card_component(
    fc: FigCraft,
    parent: int,
    x: float,
    y: float,
    button_set: int,
    pomo_bar_set: int,
) -> int:
    card = fc.node(
        "component",
        parent=parent,
        name="Pomodoro Card",
        x=x,
        y=y,
        width=182,
        height=176,
        props={
            "fill": CARD_BG,
            "stroke": CARD_BORDER,
            "strokeWeight": 1,
            "cornerRadius": 14,
            "clip": True,
        },
    )
    # Soft ambient corner glow (smooth RadialGradient in GTK4 CSS)
    fc.node("ellipse", parent=card, name="Ambient Glow Outer", x=-36, y=-36, width=136, height=136, props={"fill": "#F59E0B0E"})
    fc.node("ellipse", parent=card, name="Ambient Glow Inner", x=-16, y=-16, width=84, height=84, props={"fill": "#F59E0B10"})

    # Row 1: Segmented Focus | Break trough + Auto pill
    seg = fc.node(
        "frame",
        parent=card,
        name="Segmented Phase",
        x=11,
        y=11,
        width=96,
        height=22,
        props={"fill": "#FFFFFF0B", "stroke": "#FFFFFF17", "strokeWeight": 1, "cornerRadius": 11},
    )
    bf_id = fc.instantiate(
        button_set,
        seg,
        2,
        2,
        name="Btn Focus",
        variant={"Style": "Primary"},
        props={"width": 45, "height": 18, "cornerRadius": 9},
    )
    fc.set_props(fc.children_by_name(bf_id)["Label"]["id"], {"characters": "Focus", "fontSize": 10, "fontWeight": 700})
    bb_id = fc.instantiate(
        button_set,
        seg,
        49,
        2,
        name="Btn Break",
        variant={"Style": "Ghost"},
        props={"width": 45, "height": 18, "cornerRadius": 9},
    )
    fc.set_props(fc.children_by_name(bb_id)["Label"]["id"], {"characters": "Break", "fontSize": 10, "fontWeight": 600})

    ba_id = fc.instantiate(
        button_set,
        card,
        127,
        11,
        name="Btn Auto",
        variant={"Style": "AutoOn"},
        props={"width": 44, "height": 22, "cornerRadius": 11},
    )
    fc.set_props(fc.children_by_name(ba_id)["Label"]["id"], {"characters": "Auto", "fontSize": 10})

    # Row 2: Hero 26px Tabular Numerals + Session Dots + Status Sublabel
    fc.node(
        "text",
        parent=card,
        name="Pomodoro Readout",
        x=11,
        y=50,
        width=96,
        height=32,
        text="14:32",
        props={"fill": TEXT_BRIGHT, "fontSize": 26, "fontWeight": 700},
    )
    for i in range(4):
        fc.node(
            "ellipse",
            parent=card,
            name=f"Session Dot {i + 1}",
            x=142 + i * 8,
            y=55,
            width=5,
            height=5,
            props={"fill": DOT_RUNNING if i < 2 else "#FFFFFF29"},
        )
    fc.node(
        "text",
        parent=card,
        name="Pomodoro Sub",
        x=116,
        y=63,
        width=55,
        height=12,
        text="FOCUS",
        props={"fill": DOT_RUNNING, "fontSize": 9, "fontWeight": 700, "textAlign": "right"},
    )

    # Row 3: Glowing Linear Progress Bar (7px track inside 12px slot + 4.3px tip)
    fc.instantiate(pomo_bar_set, card, 11, 86, name="Pomodoro Bar", variant={"Level": "Active"})

    # Row 4: Joined -1m | +1m Stepper + Duration Preset Label
    stepper = fc.node(
        "frame",
        parent=card,
        name="Joined Stepper",
        x=11,
        y=118,
        width=74,
        height=22,
        props={"fill": "#FFFFFF0B", "stroke": "#FFFFFF17", "strokeWeight": 1, "cornerRadius": 11},
    )
    bm_id = fc.instantiate(
        button_set,
        stepper,
        1,
        1,
        name="Btn -1m",
        variant={"Style": "Ghost"},
        props={"width": 35, "height": 20, "cornerRadius": 9},
    )
    fc.set_props(fc.children_by_name(bm_id)["Label"]["id"], {"characters": "-1m", "fontSize": 10, "fill": "#E5E7EB"})
    fc.node("frame", parent=stepper, name="Stepper Divider", x=36, y=4, width=1, height=14, props={"fill": "#FFFFFF1F"})
    bp_id = fc.instantiate(
        button_set,
        stepper,
        38,
        1,
        name="Btn +1m",
        variant={"Style": "Ghost"},
        props={"width": 35, "height": 20, "cornerRadius": 9},
    )
    fc.set_props(fc.children_by_name(bp_id)["Label"]["id"], {"characters": "+1m", "fontSize": 10, "fill": "#E5E7EB"})
    fc.node(
        "text",
        parent=card,
        name="Session Preset",
        x=92,
        y=122,
        width=79,
        height=14,
        text="25m Focus",
        props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 600, "textAlign": "right"},
    )

    # Row 5: Bottom Capsule Dock (24px tall CTA + 26×26 Reset)
    p_id = fc.instantiate(
        button_set,
        card,
        11,
        143,
        name="Btn Primary Action",
        variant={"Style": "Primary"},
        props={"width": 128, "height": 24, "cornerRadius": 12},
    )
    fc.set_props(fc.children_by_name(p_id)["Label"]["id"], {"characters": "Pause", "fontSize": 11})

    r_id = fc.instantiate(
        button_set,
        card,
        145,
        142,
        name="Btn Reset",
        props={"width": 26, "height": 26, "cornerRadius": 13},
    )
    fc.set_props(fc.children_by_name(r_id)["Label"]["id"], {"characters": "↺", "fontSize": 13})

    return card


def _build_clipboard_row_set(
    fc: FigCraft,
    parent: int,
    x: float,
    y: float,
    key_hint_comp: int,
    pin_toggle_set: int,
) -> int:
    variants = [
        ("Default", CLIP_ITEM_BG, CLIP_ITEM_BORDER, "False"),
        ("Pinned", CLIP_ITEM_PINNED_BG, CLIP_ITEM_PINNED_BORDER, "True"),
        ("Copied", CLIP_COPIED_BG, CLIP_COPIED_BORDER, "False"),
    ]
    comp_ids: list[int] = []
    for idx, (state_name, bg, border, pin_val) in enumerate(variants):
        row = fc.node(
            "component",
            parent=parent,
            name=f"State={state_name}",
            x=x,
            y=y + idx * 38,
            width=366,
            height=26,
            props={
                "fill": bg,
                "stroke": border,
                "strokeWeight": 1,
                "cornerRadius": 9,
            },
        )
        fc.instantiate(key_hint_comp, row, 8, 5, name="Clip Key Hint")
        fc.node(
            "text",
            parent=row,
            name="Clip Preview",
            x=30,
            y=6,
            width=304,
            height=14,
            text="cargo test && cargo build",
            props={"fill": TEXT_PRIMARY, "fontSize": 12},
        )
        fc.instantiate(
            pin_toggle_set,
            row,
            340,
            3,
            name="Clip Pin Toggle",
            variant={"Pinned": pin_val},
        )
        comp_ids.append(row)
    return fc.combine_variants(comp_ids, "Clipboard Row")


def _build_clipboard_card_set(
    fc: FigCraft,
    parent: int,
    x: float,
    y: float,
    button_set: int,
    clip_row_set: int,
) -> int:
    """
    Clipboard Card COMPONENT_SET with identity-named rows (`Clip Row · A`, `Clip Row · B`, `Clip Row · C`).
    In `Layout=BPinned`, `Clip Row · B` physically sits at y=40 and `Clip Row · A` at y=72 so
    FigCraft `smartAnimate` glides Row B upward to slot 1 and Row A downward to slot 2!
    """
    txt_a = "cargo test && cargo build"
    txt_b = "https://github.com/gtk-rs/gtk4-rs"
    txt_c = "gtk4::ApplicationWindow::builder()"

    layouts = [
        (
            "Default",
            [
                ("Clip Row · A", "Default", "1", txt_a, 40, 1.0),
                ("Clip Row · B", "Default", "2", txt_b, 72, 1.0),
                ("Clip Row · C", "Default", "3", txt_c, 104, 1.0),
            ],
            0.0,
        ),
        (
            "BPinned",
            [
                ("Clip Row · B", "Pinned", "1", txt_b, 40, 1.0),
                ("Clip Row · A", "Default", "2", txt_a, 72, 1.0),
                ("Clip Row · C", "Default", "3", txt_c, 104, 1.0),
            ],
            0.0,
        ),
        (
            "Empty",
            [
                ("Clip Row · A", "Default", "1", txt_a, 40, 0.0),
                ("Clip Row · B", "Default", "2", txt_b, 72, 0.0),
                ("Clip Row · C", "Default", "3", txt_c, 104, 0.0),
            ],
            1.0,
        ),
    ]

    comp_ids: list[int] = []
    for idx, (layout_name, rows_cfg, empty_op) in enumerate(layouts):
        card = fc.node(
            "component",
            parent=parent,
            name=f"Layout={layout_name}",
            x=x + idx * 406,
            y=y,
            width=386,
            height=152,
            props={
                "fill": CARD_BG,
                "stroke": CARD_BORDER,
                "strokeWeight": 1,
                "cornerRadius": 14,
            },
        )
        fc.node(
            "text",
            parent=card,
            name="Clipboard Label",
            x=10,
            y=10,
            width=110,
            height=12,
            text="CLIPBOARD",
            props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700},
        )
        fc.node(
            "text",
            parent=card,
            name="Clipboard Toast",
            x=260,
            y=10,
            width=60,
            height=14,
            text="Copied!",
            props={"fill": DOT_MINT, "fontSize": 11, "fontWeight": 600, "textAlign": "right", "opacity": 0.0},
        )
        clear_id = fc.instantiate(
            button_set,
            card,
            328,
            8,
            name="Btn Clear",
            props={"width": 48, "height": 24},
        )
        fc.set_props(fc.children_by_name(clear_id)["Label"]["id"], {"characters": "Clear"})

        fc.node(
            "text",
            parent=card,
            name="Clipboard Empty Text",
            x=10,
            y=42,
            width=260,
            height=16,
            text="No recent copies yet",
            props={"fill": TEXT_DIM, "fontSize": 12, "opacity": empty_op},
        )

        for r_name, r_state, hint_num, r_text, ry, rop in rows_cfg:
            rid = fc.instantiate(
                clip_row_set,
                card,
                10,
                ry,
                name=r_name,
                variant={"State": r_state},
                props={"opacity": rop},
            )
            r_children = fc.children_by_name(rid)
            hint_lbl = fc.children_by_name(r_children["Clip Key Hint"]["id"])["Label"]["id"]
            fc.set_props(hint_lbl, {"characters": hint_num})
            fc.set_props(r_children["Clip Preview"]["id"], {"characters": r_text})

        comp_ids.append(card)

    return fc.combine_variants(comp_ids, "Clipboard Card")


def _build_battery_glyph_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """18×16 battery glyph set (16×10 body + 2px nub); fill bands and charging bolt."""
    specs = [
        ("Discharging", 0.87, TEXT_PRIMARY, 1.0, False),
        ("Charging", 0.62, DOT_PAUSED, 1.0, True),
        ("Full", 1.0, TEXT_PRIMARY, 1.0, False),
        ("20%", 0.20, DOT_RUNNING, 1.0, False),
        ("10%", 0.10, DOT_FINISHED, 1.0, False),
        ("Critical", 0.01, DOT_FINISHED, 1.0, False),
    ]
    ids: list[int] = []
    for idx, (name, pct, tone, op, bolt) in enumerate(specs):
        comp = fc.node(
            "component",
            parent=parent,
            name=f"State={name}",
            x=x,
            y=y + idx * 22,
            width=18,
            height=16,
            props={"fill": "#00000000"},
        )
        fc.node(
            "frame",
            parent=comp,
            name="Battery Body",
            x=0,
            y=3,
            width=16,
            height=10,
            props={"fill": "#00000000", "stroke": TEXT_MUTED, "strokeWeight": 1, "cornerRadius": 2},
        )
        fill_w = max(2.0, 12.0 * pct) if pct > 0.02 else 2.0
        fc.node(
            "frame",
            parent=comp,
            name="Battery Fill",
            x=2,
            y=5,
            width=fill_w,
            height=6,
            props={"fill": tone, "cornerRadius": 1, "opacity": op},
        )
        fc.node(
            "frame",
            parent=comp,
            name="Battery Nub",
            x=16,
            y=6,
            width=2,
            height=4,
            props={"fill": TEXT_MUTED, "cornerRadius": 1},
        )
        if bolt:
            fc.node(
                "text",
                parent=comp,
                name="Charge Bolt",
                x=3,
                y=1,
                width=10,
                height=12,
                text="⚡",
                props={"fill": BTN_PRIMARY_TEXT, "fontSize": 9, "textAlign": "center"},
            )
        ids.append(comp)
    return fc.combine_variants(ids, "Battery Glyph")


def _build_wifi_glyph_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """12×16 Wi-Fi glyph set: 3/2/1 arcs, connecting, disconnected, limited, off."""
    specs = [
        ("3", 3, TEXT_PRIMARY, 1.0, False, False),
        ("2", 2, TEXT_PRIMARY, 1.0, False, False),
        ("1", 1, TEXT_PRIMARY, 1.0, False, False),
        ("Connecting", 2, DOT_PAUSED, 0.5, False, False),
        ("Disconnected", 0, TEXT_MUTED, 0.18, False, False),
        ("Limited-NoInternet", 3, DOT_RUNNING, 1.0, True, False),
        ("Off", 0, TEXT_MUTED, 0.35, False, True),
    ]
    arcs = [
        ("Arc 1", "M1 5.5 C3.5 3.0 8.5 3.0 11 5.5"),
        ("Arc 2", "M3 8.5 C5 6.8 7 6.8 9 8.5"),
        ("Arc 3", "M5 11.5 C5.8 10.8 6.2 10.8 7 11.5"),
    ]
    ids: list[int] = []
    for idx, (name, arc_count, tone, op, dot, slash) in enumerate(specs):
        comp = fc.node(
            "component",
            parent=parent,
            name=f"State={name}",
            x=x,
            y=y + idx * 22,
            width=12,
            height=16,
            props={"fill": "#00000000"},
        )
        for ai, (arc_name, arc_path) in enumerate(arcs):
            fc.node(
                "vector",
                parent=comp,
                name=arc_name,
                x=0,
                y=0,
                path=arc_path,
                closed=False,
                props={
                    "fill": "#00000000",
                    "stroke": tone,
                    "strokeWeight": 1.2,
                    "strokeCap": "round",
                    "opacity": op if ai < arc_count else 0.0,
                },
            )
        fc.node(
            "ellipse",
            parent=comp,
            name="Connected Dot",
            x=5,
            y=13,
            width=2,
            height=2,
            props={"fill": tone, "opacity": 1.0 if arc_count > 0 and not dot else 0.0},
        )
        fc.node(
            "ellipse",
            parent=comp,
            name="Limited Dot",
            x=5,
            y=13,
            width=2,
            height=2,
            props={"fill": DOT_RUNNING, "opacity": 1.0 if dot else 0.0},
        )
        if slash:
            fc.node(
                "vector",
                parent=comp,
                name="Off Slash",
                x=0,
                y=0,
                path="M1 2 L11 14",
                closed=False,
                props={
                    "fill": "#00000000",
                    "stroke": TEXT_MUTED,
                    "strokeWeight": 1.3,
                    "strokeCap": "round",
                    "opacity": 1.0,
                },
            )
        ids.append(comp)
    return fc.combine_variants(ids, "Wi-Fi Glyph")


def _build_bluetooth_glyph_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """12×16 Bluetooth rune glyph set: Connected, Powered, Discovering, Off, Unavailable."""
    specs = [
        ("Connected", DOT_PAUSED, 1.0, False, True),
        ("Powered", TEXT_PRIMARY, 0.85, False, False),
        ("Discovering", DOT_PAUSED, 0.95, False, False),
        ("Off", TEXT_MUTED, 0.35, True, False),
        ("Unavailable", TEXT_MUTED, 0.18, False, False),
    ]
    ids: list[int] = []
    for idx, (name, tone, op, slash, connected_dot) in enumerate(specs):
        comp = fc.node(
            "component",
            parent=parent,
            name=f"State={name}",
            x=x,
            y=y + idx * 22,
            width=12,
            height=16,
            props={"fill": "#00000000"},
        )
        fc.node(
            "vector",
            parent=comp,
            name="BT Spine",
            x=0,
            y=0,
            path="M6 1.5 L6 14.5 L10 11 L2 5 M2 11 L10 5 L6 1.5",
            closed=False,
            props={
                "fill": "#00000000",
                "stroke": tone,
                "strokeWeight": 1.25,
                "strokeCap": "round",
                "strokeJoin": "round",
                "opacity": op,
            },
        )
        if connected_dot:
            fc.node(
                "ellipse",
                parent=comp,
                name="Connected Dot",
                x=9.5,
                y=12.5,
                width=2.5,
                height=2.5,
                props={"fill": DOT_MINT},
            )
        if slash:
            fc.node(
                "vector",
                parent=comp,
                name="Off Slash",
                x=0,
                y=0,
                path="M1 2 L11 14",
                closed=False,
                props={
                    "fill": "#00000000",
                    "stroke": TEXT_MUTED,
                    "strokeWeight": 1.3,
                    "strokeCap": "round",
                    "opacity": 1.0,
                },
            )
        ids.append(comp)
    return fc.combine_variants(ids, "Bluetooth Glyph")


def _build_system_cluster_component(
    fc: FigCraft, parent: int, x: float, y: float, battery_set: int, wifi_set: int
) -> int:
    """Fixed 34×16 cluster: 18px battery + 4px gap + 12px Wi-Fi."""
    comp = fc.node(
        "component",
        parent=parent,
        name="System Cluster",
        x=x,
        y=y,
        width=34,
        height=16,
        props={"fill": "#00000000"},
    )
    fc.instantiate(battery_set, comp, 0, 0, name="Battery", variant={"State": "Discharging"})
    fc.instantiate(wifi_set, comp, 22, 0, name="Wi-Fi", variant={"State": "3"})
    return comp


def _build_system_host_set(
    fc: FigCraft, parent: int, x: float, y: float, cluster: int
) -> int:
    """34×16 clock/cluster handoff host (`Mode=Clock | Cluster`)."""
    clock = fc.node(
        "component",
        parent=parent,
        name="Mode=Clock",
        x=x,
        y=y,
        width=34,
        height=16,
        props={"fill": "#00000000"},
    )
    fc.node(
        "text",
        parent=clock,
        name="Pill Clock",
        x=0,
        y=1,
        width=34,
        height=14,
        text="14:32",
        props={"fill": TEXT_MUTED, "fontSize": 11, "fontWeight": 600, "textAlign": "right"},
    )
    cluster_mode = fc.node(
        "component",
        parent=parent,
        name="Mode=Cluster",
        x=x + 44,
        y=y,
        width=34,
        height=16,
        props={"fill": "#00000000"},
    )
    fc.instantiate(cluster, cluster_mode, 0, 0, name="System Cluster")
    return fc.combine_variants([clock, cluster_mode], "System Host / Clock")


def _build_tray_button_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """28×28 tray button set: Default / Hover / Press / Active, 16×16 icon tile."""
    specs = [
        ("Default", "#00000000", "#00000000"),
        ("Hover", "#FFFFFF12", "#FFFFFF1A"),
        ("Press", "#FFFFFF24", "#FFFFFF2E"),
        ("Active", "#34D39933", "#34D39973"),
    ]
    ids: list[int] = []
    for idx, (name, fill, stroke) in enumerate(specs):
        comp = fc.node(
            "component",
            parent=parent,
            name=f"State={name}",
            x=x,
            y=y + idx * 32,
            width=28,
            height=28,
            props={"fill": fill, "stroke": stroke, "strokeWeight": 1, "cornerRadius": 8},
        )
        fc.node(
            "frame",
            parent=comp,
            name="Icon Tile",
            x=6,
            y=6,
            width=16,
            height=16,
            props={"fill": "#FFFFFF12", "stroke": "#FFFFFF1A", "strokeWeight": 1, "cornerRadius": 4},
        )
        fc.node(
            "text",
            parent=comp,
            name="Icon Glyph",
            x=6,
            y=6,
            width=16,
            height=16,
            text="◈",
            props={"fill": TEXT_PRIMARY, "fontSize": 10, "textAlign": "center"},
        )
        ids.append(comp)
    return fc.combine_variants(ids, "Tray Button")


def _build_tray_overflow_component(fc: FigCraft, parent: int, x: float, y: float) -> int:
    comp = fc.node(
        "component",
        parent=parent,
        name="Tray Overflow +N",
        x=x,
        y=y,
        width=28,
        height=28,
        props={"fill": "#FFFFFF12", "stroke": "#FFFFFF1A", "strokeWeight": 1, "cornerRadius": 8},
    )
    fc.node(
        "text",
        parent=comp,
        name="Overflow Text",
        x=0,
        y=7,
        width=28,
        height=14,
        text="+2",
        props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700, "textAlign": "center"},
    )
    return comp


def _build_system_popover_set(fc: FigCraft, parent: int, x: float, y: float) -> int:
    """236×132 Bento-style detail popover set: Type=Battery | Wi-Fi | Bluetooth."""
    variants = [
        ("Battery", "BATTERY", "Charging", "#60A5FA1F", "#60A5FA4D", "#93C5FD"),
        ("Wi-Fi", "WI-FI", "Connected", "#34D3991F", "#34D3994D", "#6EE7B7"),
        ("Bluetooth", "BLUETOOTH", "1 connected", "#60A5FA1F", "#60A5FA4D", "#93C5FD"),
    ]
    ids: list[int] = []
    for idx, (name, title, pill_text, pill_bg, pill_border, pill_fg) in enumerate(variants):
        comp = fc.node(
            "component",
            parent=parent,
            name=f"Type={name}",
            x=x,
            y=y + idx * 144,
            width=236,
            height=132,
            props={"fill": "#141720F5", "stroke": "#FFFFFF14", "strokeWeight": 1, "cornerRadius": 16},
        )
        fc.node(
            "text",
            parent=comp,
            name="Popover Title",
            x=14,
            y=14,
            width=120,
            height=14,
            text=title,
            props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700, "letterSpacing": 0.8},
        )
        fc.node(
            "frame",
            parent=comp,
            name="Status Pill",
            x=146,
            y=12,
            width=76,
            height=18,
            props={"fill": pill_bg, "stroke": pill_border, "strokeWeight": 1, "cornerRadius": 999},
        )
        fc.node(
            "text",
            parent=comp,
            name="Status Pill Text",
            x=146,
            y=15,
            width=76,
            height=12,
            text=pill_text,
            props={"fill": pill_fg, "fontSize": 9, "fontWeight": 700, "textAlign": "center"},
        )
        if name == "Battery":
            fc.node("text", parent=comp, name="Metric", x=14, y=38, width=80, height=26, text="87%", props={"fill": TEXT_BRIGHT, "fontSize": 22, "fontWeight": 700})
            fc.node("text", parent=comp, name="Time", x=74, y=45, width=148, height=16, text="3h 42m to full", props={"fill": TEXT_MUTED, "fontSize": 11, "textAlign": "right"})
            fc.node("frame", parent=comp, name="Track", x=14, y=76, width=208, height=5, props={"fill": "#FFFFFF17", "cornerRadius": 999})
            fc.node("frame", parent=comp, name="Fill", x=14, y=76, width=181, height=5, props={"fill": DOT_PAUSED, "cornerRadius": 999})
            fc.node("text", parent=comp, name="Meta", x=14, y=96, width=208, height=16, text="Health 73% · 142 cycles", props={"fill": TEXT_MUTED, "fontSize": 10})
        elif name == "Wi-Fi":
            fc.node("text", parent=comp, name="SSID", x=14, y=38, width=150, height=18, text="ukkasyah_5G", props={"fill": TEXT_BRIGHT, "fontSize": 14, "fontWeight": 700})
            fc.node("text", parent=comp, name="Signal", x=170, y=41, width=52, height=14, text="79%", props={"fill": TEXT_MUTED, "fontSize": 11, "fontWeight": 600, "textAlign": "right"})
            fc.node("frame", parent=comp, name="Track", x=14, y=64, width=208, height=4, props={"fill": "#FFFFFF17", "cornerRadius": 999})
            fc.node("frame", parent=comp, name="Fill", x=14, y=64, width=164, height=4, props={"fill": DOT_MINT, "cornerRadius": 999})
            fc.node("frame", parent=comp, name="Action Btn", x=14, y=88, width=208, height=28, props={"fill": "#FFFFFF0F", "stroke": "#FFFFFF1A", "strokeWeight": 1, "cornerRadius": 10})
            fc.node("text", parent=comp, name="Action Text", x=14, y=95, width=208, height=14, text="Open Network Settings", props={"fill": TEXT_BRIGHT, "fontSize": 10, "fontWeight": 600, "textAlign": "center"})
        else:
            fc.node("frame", parent=comp, name="Device Row", x=14, y=42, width=208, height=32, props={"fill": "#FFFFFF0A", "stroke": "#FFFFFF14", "strokeWeight": 1, "cornerRadius": 10})
            fc.node("ellipse", parent=comp, name="Device Dot", x=24, y=55, width=6, height=6, props={"fill": DOT_PAUSED})
            fc.node("text", parent=comp, name="Device Name", x=38, y=51, width=174, height=14, text="Sony WH-1000XM5", props={"fill": TEXT_BRIGHT, "fontSize": 11, "fontWeight": 600})
            fc.node("frame", parent=comp, name="Action Btn", x=14, y=88, width=208, height=28, props={"fill": "#FFFFFF0F", "stroke": "#FFFFFF1A", "strokeWeight": 1, "cornerRadius": 10})
            fc.node("text", parent=comp, name="Action Text", x=14, y=95, width=208, height=14, text="Open Bluetooth Settings", props={"fill": TEXT_BRIGHT, "fontSize": 10, "fontWeight": 600, "textAlign": "center"})
        ids.append(comp)
    return fc.combine_variants(ids, "System Detail Popover")


def _build_system_hud_status_set(
    fc: FigCraft, parent: int, x: float, y: float, battery_set: int, wifi_set: int
) -> int:
    """224×34 transient HUD set for battery-low and Wi-Fi status changes."""
    variants = [
        ("BatteryLow", "Critical", "18%", DOT_FINISHED, 0.18),
        ("Wifi", "Off", "OFF", TEXT_MUTED, 0.0),
    ]
    ids: list[int] = []
    for idx, (name, glyph_state, label, accent, progress) in enumerate(variants):
        comp = fc.node(
            "component",
            parent=parent,
            name=f"Mode={name}",
            x=x,
            y=y + idx * 44,
            width=224,
            height=34,
            props={"fill": "#00000000"},
        )
        if name == "BatteryLow":
            fc.instantiate(battery_set, comp, 14, 9, name="Battery Icon", variant={"State": glyph_state})
        else:
            fc.instantiate(wifi_set, comp, 16, 9, name="Wi-Fi Icon", variant={"State": glyph_state})
        fc.node(
            "text",
            parent=comp,
            name="HUD Label",
            x=40,
            y=9,
            width=50,
            height=16,
            text=label,
            props={"fill": accent, "fontSize": 11, "fontWeight": 700},
        )
        fc.node(
            "frame",
            parent=comp,
            name="HUD Track",
            x=96,
            y=15,
            width=100,
            height=4,
            props={"fill": "#FFFFFF14", "cornerRadius": 2},
        )
        fc.node(
            "frame",
            parent=comp,
            name="HUD Fill",
            x=96,
            y=15,
            width=max(2.0, 100.0 * progress),
            height=4,
            props={"fill": accent, "cornerRadius": 2, "opacity": 1.0 if progress > 0 else 0.0},
        )
        ids.append(comp)
    return fc.combine_variants(ids, "System HUD Battery/Wi-Fi")


def _build_clipboard_header_component(
    fc: FigCraft,
    parent: int,
    x: float,
    y: float,
) -> int:
    """364×24 Clipboard header (v0.4): title + Copied! + Clear only (no system icons)."""
    comp = fc.node(
        "component",
        parent=parent,
        name="Clipboard Header",
        x=x,
        y=y,
        width=364,
        height=24,
        props={"fill": "#00000000"},
    )
    fc.node(
        "text",
        parent=comp,
        name="Section Label",
        x=0,
        y=5,
        width=82,
        height=14,
        text="CLIPBOARD",
        props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700, "letterSpacing": 0.6},
    )
    fc.node(
        "text",
        parent=comp,
        name="Clip Status",
        x=232,
        y=5,
        width=60,
        height=14,
        text="Copied!",
        props={"fill": DOT_MINT, "fontSize": 11, "fontWeight": 600, "textAlign": "right"},
    )
    fc.node(
        "frame",
        parent=comp,
        name="Clear Button",
        x=300,
        y=0,
        width=64,
        height=24,
        props={"fill": BTN_BG, "stroke": BTN_BORDER, "strokeWeight": 1, "cornerRadius": 8},
    )
    fc.node(
        "text",
        parent=comp,
        name="Clear Label",
        x=300,
        y=5,
        width=64,
        height=14,
        text="Clear",
        props={"fill": TEXT_PRIMARY, "fontSize": 10, "fontWeight": 600, "textAlign": "center"},
    )
    return comp


def _build_top_bar_set(
    fc: FigCraft,
    parent: int,
    x: float,
    y: float,
    battery_set: int,
    wifi_set: int,
    bluetooth_set: int,
    tray_button: int,
    overflow: int,
) -> int:
    """386×32 Top Bar (v0.4.1): Left Pin (28×28) · Right Battery + Wi-Fi + Bluetooth + 1px hairline + Tray (3 or 2+N)."""
    states = [("False", False), ("True", True)]
    ids: list[int] = []
    for idx, (pin_val, is_pinned) in enumerate(states):
        comp = fc.node(
            "component",
            parent=parent,
            name=f"Pinned={pin_val}",
            x=x,
            y=y + idx * 40,
            width=386,
            height=32,
            props={"fill": "#00000000"},
        )
        fc.node(
            "frame",
            parent=comp,
            name="Pin Button",
            x=0,
            y=2,
            width=28,
            height=28,
            props={
                "fill": "#F59E0B29" if is_pinned else "#00000000",
                "stroke": "#F59E0B73" if is_pinned else "#00000000",
                "strokeWeight": 1,
                "cornerRadius": 8,
            },
        )
        pin_color = BTN_PRIMARY_TEXT if is_pinned else TEXT_MUTED
        fc.node(
            "vector",
            parent=comp,
            name="Pin Glyph",
            x=6,
            y=8,
            path="M9.5 2.5 L13.5 6.5 L11.4 8.6 L11.0 11.0 L5.0 5.0 L7.4 4.6 Z",
            closed=True,
            props={
                "fill": pin_color if is_pinned else "#00000000",
                "stroke": pin_color,
                "strokeWeight": 1.4,
                "strokeJoin": "round",
            },
        )
        fc.node(
            "vector",
            parent=comp,
            name="Pin Needle",
            x=6,
            y=8,
            path="M8.0 8.0 L3.0 13.0",
            closed=False,
            props={
                "stroke": pin_color,
                "strokeWeight": 1.4,
                "strokeCap": "round",
            },
        )
        # Caffeine Keep-Awake button (x=30)
        caf_color = BTN_PRIMARY_TEXT if is_pinned else TEXT_MUTED
        fc.node(
            "frame",
            parent=comp,
            name="Caffeine Button",
            x=30,
            y=2,
            width=28,
            height=28,
            props={
                "fill": "#F59E0B24" if is_pinned else "#00000000",
                "stroke": "#00000000",
                "strokeWeight": 1,
                "cornerRadius": 8,
            },
        )
        fc.node(
            "vector",
            parent=comp,
            name="Caffeine Cup",
            x=36,
            y=8,
            path="M3 6.5 H11 V11 C11 12.7 9.7 13.8 7 13.8 C4.3 13.8 3 12.7 3 11 Z",
            closed=True,
            props={
                "fill": caf_color if is_pinned else "#00000000",
                "stroke": caf_color,
                "strokeWeight": 1.35,
                "strokeJoin": "round",
            },
        )
        fc.node(
            "vector",
            parent=comp,
            name="Caffeine Handle",
            x=36,
            y=8,
            path="M11 7.5 H12.6 C13.5 7.5 13.8 8.3 13.8 9.2 C13.8 10.1 13.5 10.8 12.6 10.8 H11",
            closed=False,
            props={"stroke": caf_color, "strokeWeight": 1.3, "strokeCap": "round"},
        )
        fc.node(
            "vector",
            parent=comp,
            name="Caffeine Steam",
            x=36,
            y=8,
            path="M5.5 2.5 C5.0 3.4 6.0 4.0 5.5 4.9 M8.5 2.5 C8.0 3.4 9.0 4.0 8.5 4.9",
            closed=False,
            props={"stroke": caf_color, "strokeWeight": 1.2, "strokeCap": "round"},
        )
        # Calendar Glance button (x=60)
        fc.node(
            "frame",
            parent=comp,
            name="Calendar Button",
            x=60,
            y=2,
            width=28,
            height=28,
            props={"fill": "#00000000", "stroke": "#00000000", "strokeWeight": 1, "cornerRadius": 8},
        )
        fc.node(
            "frame",
            parent=comp,
            name="Calendar Box",
            x=67,
            y=10,
            width=14,
            height=12,
            props={"fill": "#00000000", "stroke": TEXT_MUTED, "strokeWeight": 1.3, "cornerRadius": 3},
        )
        fc.node("frame", parent=comp, name="Calendar Bar", x=68, y=13.5, width=12, height=1.2, props={"fill": TEXT_MUTED})
        if is_pinned:
            fc.node("ellipse", parent=comp, name="Calendar Dot", x=76, y=17, width=3.5, height=3.5, props={"fill": DOT_PAUSED})
        # Right status cluster: Controls (171) + Battery (201) + Wi-Fi (231) + Bluetooth (261) + Hairline (293) + Tray (298..386)
        fc.node(
            "frame",
            parent=comp,
            name="Controls Button",
            x=171,
            y=2,
            width=28,
            height=28,
            props={"fill": "#00000000", "stroke": "#FFFFFF00", "strokeWeight": 1, "cornerRadius": 8},
        )
        fc.node(
            "vector",
            parent=comp,
            name="Controls Glyph",
            x=177,
            y=8,
            path="M2.5 5.5 H13.5 M2.5 10.5 H13.5",
            closed=False,
            props={"stroke": TEXT_PRIMARY, "strokeWeight": 1.35, "strokeCap": "round"},
        )
        fc.node("ellipse", parent=comp, name="Knob 1", x=186, y=11.5, width=4, height=4, props={"fill": TEXT_BRIGHT})
        fc.node("ellipse", parent=comp, name="Knob 2", x=180, y=16.5, width=4, height=4, props={"fill": TEXT_BRIGHT})
        fc.node(
            "frame",
            parent=comp,
            name="Battery Button",
            x=201,
            y=2,
            width=28,
            height=28,
            props={"fill": "#00000000", "stroke": "#FFFFFF00", "strokeWeight": 1, "cornerRadius": 8},
        )
        fc.instantiate(battery_set, comp, 207, 10, name="Battery Glyph", variant={"State": "Charging"})
        fc.node(
            "frame",
            parent=comp,
            name="Wi-Fi Button",
            x=231,
            y=2,
            width=28,
            height=28,
            props={"fill": "#00000000", "stroke": "#FFFFFF00", "strokeWeight": 1, "cornerRadius": 8},
        )
        fc.instantiate(wifi_set, comp, 239, 8, name="Wi-Fi Glyph", variant={"State": "3"})
        fc.node(
            "frame",
            parent=comp,
            name="Bluetooth Button",
            x=261,
            y=2,
            width=28,
            height=28,
            props={"fill": "#00000000", "stroke": "#FFFFFF00", "strokeWeight": 1, "cornerRadius": 8},
        )
        fc.instantiate(bluetooth_set, comp, 269, 8, name="Bluetooth Glyph", variant={"State": "Connected"})
        fc.node(
            "frame",
            parent=comp,
            name="Hairline",
            x=293,
            y=8,
            width=1,
            height=16,
            props={"fill": "#FFFFFF1A"},
        )
        fc.node(
            "frame",
            parent=comp,
            name="Tray Slot",
            x=298,
            y=2,
            width=88,
            height=28,
            props={"fill": "#00000000"},
        )
        fc.instantiate(tray_button, comp, 298, 2, name="Tray A", variant={"State": "Default"})
        fc.instantiate(tray_button, comp, 328, 2, name="Tray B", variant={"State": "Default"})
        if is_pinned:
            fc.instantiate(overflow, comp, 358, 2, name="Tray Overflow")
        else:
            fc.instantiate(tray_button, comp, 358, 2, name="Tray C", variant={"State": "Default"})
        ids.append(comp)
    return fc.combine_variants(ids, "Top Bar")


def build_page1_foundations(fc: FigCraft) -> Foundation:
    """Page 1: Foundations, Color Tokens, Pill States, and all Reusable COMPONENT Masters."""
    fc.command("page.rename", {"name": "01 · Foundations & Components"})
    fc.command("page.setBackground", {"color": CANVAS_BG})
    p1 = fc.node(
        "frame",
        name="Foundations & Components",
        x=0,
        y=0,
        width=1760,
        height=2100,
        props={"fill": CANVAS_BG},
    )
    fc.node(
        "text",
        parent=p1,
        x=40,
        y=28,
        width=820,
        height=28,
        text="Notch Linux (Rust + GTK4 · X11) — Foundations & Reusable Components",
        props={"fill": TEXT_BRIGHT, "fontSize": 20, "fontWeight": 700},
    )

    # 1. Foundation Component Masters
    fc.node(
        "text",
        parent=p1,
        x=40,
        y=558,
        width=900,
        height=20,
        text="Foundation Component Library (COMPONENT & COMPONENT_SET Masters · Single-Object Morphing Ready)",
        props={"fill": TEXT_BRIGHT, "fontSize": 14, "fontWeight": 700},
    )

    # Row 1: Atoms & Buttons
    fc.node("text", parent=p1, x=40, y=590, width=110, height=14, text="Color Swatch", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    swatch_comp = fc.node("component", parent=p1, name="Color Swatch", x=40, y=610, width=104, height=78, props={"fill": "#00000000"})
    fc.node("frame", parent=swatch_comp, name="Swatch Chip", x=0, y=0, width=104, height=56, props={"fill": SHELL_BG, "stroke": SHELL_BORDER, "strokeWeight": 1, "cornerRadius": 10})
    fc.node("text", parent=swatch_comp, name="Swatch Label", x=0, y=62, width=104, height=16, text="Token", props={"fill": TEXT_MUTED, "fontSize": 11, "fontWeight": 600})

    fc.node("text", parent=p1, x=176, y=590, width=100, height=14, text="Pill Timer Badge", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    badge_comp = fc.node("component", parent=p1, name="Pill Timer Badge", x=176, y=610, width=54, height=20, props={"fill": "#F59E0B2E", "stroke": "#F59E0B66", "strokeWeight": 1, "cornerRadius": 999})
    fc.node("text", parent=badge_comp, name="Pill Timer Text", x=0, y=3, width=54, height=14, text="14:32", props={"fill": BTN_PRIMARY_TEXT, "fontSize": 11, "fontWeight": 700, "textAlign": "center"})

    fc.node("text", parent=p1, x=280, y=590, width=100, height=14, text="Media Clear Pill", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    clear_pill_comp = fc.node("component", parent=p1, name="Media Clear Pill", x=280, y=610, width=64, height=18, props={"fill": "#FFFFFF10", "stroke": "#FFFFFF1A", "strokeWeight": 1, "cornerRadius": 999})
    fc.node("text", parent=clear_pill_comp, name="Media Clear Text", x=0, y=3, width=64, height=12, text="Clear ×", props={"fill": TEXT_MUTED, "fontSize": 9, "fontWeight": 600, "textAlign": "center"})

    fc.node("text", parent=p1, x=396, y=590, width=80, height=14, text="Clip Key Hint", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    key_hint_comp = fc.node("component", parent=p1, name="Clip Key Hint", x=396, y=610, width=16, height=16, props={"fill": "#FFFFFF0F", "stroke": "#FFFFFF14", "strokeWeight": 1, "cornerRadius": 5})
    fc.node("text", parent=key_hint_comp, name="Label", x=0, y=2, width=16, height=12, text="1", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700, "textAlign": "center"})

    fc.node("text", parent=p1, x=480, y=590, width=130, height=14, text="Clip Pin Toggle (Set)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    pin_f = fc.node("component", parent=p1, name="Pinned=False", x=500, y=630, width=22, height=20, props={"fill": "#00000000", "stroke": "#00000000", "strokeWeight": 1, "cornerRadius": 6})
    fc.node("vector", parent=pin_f, name="Pin Head", x=5, y=4, path="M7.1 1.9 L10.1 4.9 L8.6 6.5 L8.3 8.3 L3.8 3.8 L5.6 3.5 Z", closed=True, props={"fill": "#00000000", "stroke": CLIP_PIN_MUTED_TEXT, "strokeWeight": 1.25, "strokeJoin": "round"})
    fc.node("vector", parent=pin_f, name="Pin Needle", x=5, y=4, path="M6.0 6.0 L2.3 9.8", closed=False, props={"stroke": CLIP_PIN_MUTED_TEXT, "strokeWeight": 1.25, "strokeCap": "round"})
    pin_t = fc.node("component", parent=p1, name="Pinned=True", x=532, y=630, width=22, height=20, props={"fill": CLIP_PIN_ACTIVE_BG, "stroke": CLIP_PIN_ACTIVE_BORDER, "strokeWeight": 1, "cornerRadius": 6})
    fc.node("vector", parent=pin_t, name="Pin Head", x=5, y=4, path="M7.1 1.9 L10.1 4.9 L8.6 6.5 L8.3 8.3 L3.8 3.8 L5.6 3.5 Z", closed=True, props={"fill": BTN_PRIMARY_TEXT, "stroke": BTN_PRIMARY_TEXT, "strokeWeight": 1.25, "strokeJoin": "round"})
    fc.node("vector", parent=pin_t, name="Pin Needle", x=5, y=4, path="M6.0 6.0 L2.3 9.8", closed=False, props={"stroke": BTN_PRIMARY_TEXT, "strokeWeight": 1.25, "strokeCap": "round"})
    pin_toggle_set = fc.combine_variants([pin_f, pin_t], "Clip Pin Toggle")

    fc.node("text", parent=p1, x=600, y=590, width=420, height=14, text="Button (Component Set · 7 Styles)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    button_set = _build_button_set(fc, p1, 620, 630)

    fc.node("text", parent=p1, x=1320, y=552, width=220, height=14, text="Pomodoro Bar (Set · Concept B)", props={"fill": DOT_RUNNING, "fontSize": 10, "fontWeight": 700})
    pomo_bar_set = _build_pomodoro_bar_set(fc, p1, 1340, 588)

    # Row 2: Morphable Molecules
    fc.node("text", parent=p1, x=40, y=736, width=280, height=14, text="Status Morph (Set · 16×16 Unified Eq ↔ Dot)", props={"fill": DOT_MINT, "fontSize": 10, "fontWeight": 700})
    status_morph_set = _build_status_morph_set(fc, p1, 60, 776)

    fc.node("text", parent=p1, x=308, y=736, width=250, height=14, text="System HUD Bar (Set · 7 Modes)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    hud_bar_comp = _build_system_hud_bar_component(fc, p1, 328, 776)

    fc.node("text", parent=p1, x=580, y=736, width=220, height=14, text="Scrubber (Set · Concentric Bloom)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    scrubber_set = _build_scrubber_set(fc, p1, 600, 776)

    fc.node("text", parent=p1, x=836, y=736, width=280, height=14, text="Pill Bar (Set · Collapsed & Seamless)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    pill_bar_set = _build_pill_bar_set(fc, p1, 856, 776, status_morph_set, badge_comp, hud_bar_comp)

    fc.node("text", parent=p1, x=1140, y=736, width=280, height=14, text="Clipboard Row (Set · Default | Pinned | Copied)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    clip_row_set = _build_clipboard_row_set(fc, p1, 1160, 776, key_hint_comp, pin_toggle_set)

    # Row 3: Organisms
    fc.node("text", parent=p1, x=40, y=1112, width=220, height=14, text="Media Card (Component · 196×176)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    media_card_comp = _build_media_card_component(fc, p1, 40, 1134, clear_pill_comp, status_morph_set, scrubber_set, button_set)

    fc.node("text", parent=p1, x=276, y=1112, width=220, height=14, text="Pomodoro Card (Component · 182×176)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    pomo_card_comp = _build_pomodoro_card_component(fc, p1, 276, 1134, button_set, pomo_bar_set)

    fc.node("text", parent=p1, x=498, y=1112, width=420, height=14, text="Clipboard Card (Set · Layout=Default | BPinned | Empty)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    clip_card_set = _build_clipboard_card_set(fc, p1, 518, 1154, button_set, clip_row_set)

    # Row 4: System Mirror (Flow I) — battery, Wi-Fi, Bluetooth, tray, popover, header
    fc.node("text", parent=p1, x=40, y=1320, width=1400, height=18, text="System Mirror Foundations (Flow I) · Battery / Wi-Fi / Bluetooth / Tray / Popover / Clipboard Header", props={"fill": TEXT_BRIGHT, "fontSize": 14, "fontWeight": 700})
    fc.node("text", parent=p1, x=40, y=1344, width=70, height=14, text="Battery", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    battery_glyph = _build_battery_glyph_set(fc, p1, 40, 1370)
    fc.node("text", parent=p1, x=115, y=1344, width=70, height=14, text="Wi-Fi", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    wifi_glyph = _build_wifi_glyph_set(fc, p1, 115, 1370)
    fc.node("text", parent=p1, x=185, y=1344, width=70, height=14, text="Bluetooth", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    bluetooth_glyph = _build_bluetooth_glyph_set(fc, p1, 185, 1370)
    fc.node("text", parent=p1, x=255, y=1344, width=85, height=14, text="Cluster", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    system_cluster = _build_system_cluster_component(fc, p1, 255, 1370, battery_glyph, wifi_glyph)
    fc.node("text", parent=p1, x=330, y=1344, width=90, height=14, text="Pill Host", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    system_host = _build_system_host_set(fc, p1, 330, 1370, system_cluster)
    fc.node("text", parent=p1, x=425, y=1344, width=70, height=14, text="Tray Btn", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    tray_button = _build_tray_button_set(fc, p1, 425, 1370)
    fc.node("text", parent=p1, x=495, y=1344, width=80, height=14, text="Overflow +N", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    tray_overflow = _build_tray_overflow_component(fc, p1, 495, 1370)
    fc.node("text", parent=p1, x=585, y=1344, width=220, height=14, text="System Detail Popover (Set)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    system_popover = _build_system_popover_set(fc, p1, 585, 1370)
    fc.node("text", parent=p1, x=845, y=1344, width=364, height=14, text="Clipboard Header (364×24 · Title + Copied! + Clear)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    clipboard_header = _build_clipboard_header_component(fc, p1, 845, 1370)
    fc.node("text", parent=p1, x=1235, y=1344, width=320, height=14, text="System HUD Battery / Wi-Fi (Set)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    system_hud_status = _build_system_hud_status_set(fc, p1, 1235, 1370, battery_glyph, wifi_glyph)

    # Row 5: v0.4.1 Top Bar (386×32 inside 408×382 Single Bento Shell)
    fc.node("text", parent=p1, x=40, y=1720, width=1400, height=18, text="v0.4.1 Top Bar (386×32 inside 408×382 Single Bento Shell · Left Pin 28×28 · Right Battery + Wi-Fi + Bluetooth + Hairline + Tray)", props={"fill": TEXT_BRIGHT, "fontSize": 14, "fontWeight": 700})
    fc.node("text", parent=p1, x=40, y=1746, width=420, height=14, text="Top Bar (Set · Pinned=False | Pinned=True · 28×28 targets · 16px glyphs)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
    top_bar_set = _build_top_bar_set(fc, p1, 40, 1768, battery_glyph, wifi_glyph, bluetooth_glyph, tray_button, tray_overflow)

    fnd = Foundation(
        swatch=swatch_comp,
        status_morph=status_morph_set,
        button=button_set,
        pill_timer_badge=badge_comp,
        system_hud_bar=hud_bar_comp,
        pill_bar=pill_bar_set,
        media_clear_pill=clear_pill_comp,
        scrubber=scrubber_set,
        media_card=media_card_comp,
        pomodoro_bar=pomo_bar_set,
        pomodoro_card=pomo_card_comp,
        clip_key_hint=key_hint_comp,
        clip_pin_toggle=pin_toggle_set,
        clipboard_row=clip_row_set,
        clipboard_card=clip_card_set,
        battery_glyph=battery_glyph,
        wifi_glyph=wifi_glyph,
        bluetooth_glyph=bluetooth_glyph,
        system_cluster=system_cluster,
        system_host=system_host,
        tray_button=tray_button,
        tray_overflow=tray_overflow,
        system_popover=system_popover,
        clipboard_header=clipboard_header,
        system_hud_status=system_hud_status,
        top_bar=top_bar_set,
    )

    # 2. Swatches using Color Swatch INSTANCEs
    swatches = [
        ("Capsule BG", SHELL_BG, 40),
        ("Bento Card", "#1A1D24", 160),
        ("Playing / Mint", DOT_MINT, 280),
        ("Converging", DOT_CONVERGING, 400),
        ("Timer Running", DOT_RUNNING, 520),
        ("Paused", DOT_PAUSED, 640),
        ("Idle Dot", DOT_IDLE, 760),
        ("Timer Done", DOT_FINISHED, 880),
    ]
    for label, color, sx in swatches:
        sw_id = fc.instantiate(fnd.swatch, p1, sx, 84, name=f"Swatch · {label}")
        ch = fc.children_by_name(sw_id)
        fc.set_props(ch["Swatch Chip"]["id"], {"fill": color})
        fc.set_props(ch["Swatch Label"]["id"], {"characters": label})

    # 3. Collapsed Pill States using Pill Bar INSTANCEs
    fc.node(
        "text",
        parent=p1,
        x=40,
        y=196,
        width=480,
        height=20,
        text="Collapsed Pill States (224×34 · 288×34)",
        props={"fill": TEXT_BRIGHT, "fontSize": 14, "fontWeight": 700},
    )

    states = [
        ("Idle", 224, "DotIdle", None, "Notch", None, 232),
        ("Media Playing", 224, "Playing", None, "♪ Midnight City", None, 284),
        ("Timer Only", 224, "DotFocus", None, "Pomodoro", ("14:32", "#F59E0B2E", "#F59E0B66"), 336),
        ("Media + Pomodoro", 288, "Playing", None, "♪ Midnight City", ("14:32", "#F59E0B2E", "#F59E0B66"), 388),
        ("Media + Paused", 288, "DotPaused", None, "♪ Midnight City", ("14:32 ⏸", "#60A5FA29", "#60A5FA61"), 440),
        ("Media + Done", 288, "DotIdle", DOT_FINISHED, "♪ Midnight City", ("Done!", "#EF444438", "#EF444473"), 492),
    ]
    for s_name, s_w, st_state, st_color, s_title, s_badge, sy in states:
        fc.node("text", parent=p1, x=40, y=sy + 9, width=150, height=16, text=s_name, props={"fill": TEXT_MUTED, "fontSize": 12, "fontWeight": 600})
        place_pill(
            fc,
            fnd,
            p1,
            210,
            sy,
            s_w,
            seamless=False,
            status_state=st_state,
            status_color=st_color,
            title_text=s_title,
            timer_badge=s_badge,
            badge_text_color=DOT_PAUSED if s_badge and "⏸" in s_badge[0] else (DOT_FINISHED if s_badge and s_badge[0] == "Done!" else BTN_PRIMARY_TEXT),
            name=f"Pill · {s_name}",
        )

    # 3b. v0.4 Collapsed Pill Quiet-Cluster States (Clock default vs Abnormal only)
    fc.node(
        "text",
        parent=p1,
        x=560,
        y=196,
        width=680,
        height=20,
        text="v0.4 Collapsed Pill Quiet-Cluster States (Clock default · Abnormal icon(s) only)",
        props={"fill": TEXT_BRIGHT, "fontSize": 14, "fontWeight": 700},
    )
    quiet_states = [
        ("Normal (Clock)", 224, "Playing", "♪ Midnight City", None, True, "Discharging", "3", 232),
        ("Charging Only", 224, "Playing", "♪ Midnight City", None, False, "Charging", "3", 284),
        ("Battery ≤20%", 224, "DotFocus", "Pomodoro", "14:32", False, "20%", "3", 336),
        ("Wi-Fi Off", 224, "DotIdle", "Notch", None, False, "Discharging", "Off", 388),
        ("Wi-Fi Limited", 224, "Playing", "♪ Midnight City", None, False, "Discharging", "Limited-NoInternet", 440),
        ("Both Abnormal", 288, "Playing", "♪ Midnight City", "14:32", False, "10%", "Off", 492),
    ]
    for q_name, q_w, q_st, q_title, q_badge, q_clock, q_bat, q_wifi, qy in quiet_states:
        fc.node("text", parent=p1, x=560, y=qy + 9, width=150, height=16, text=q_name, props={"fill": TEXT_MUTED, "fontSize": 12, "fontWeight": 600})
        _place_system_pill(
            fc,
            fnd,
            p1,
            720,
            qy,
            q_w,
            q_title,
            battery_state=q_bat,
            wifi_state=q_wifi,
            clock_mode=q_clock,
            timer_badge=q_badge,
            status_state=q_st,
            name=f"Quiet Pill · {q_name}",
        )

    return fnd


# ==============================================================================
# Shared Component Instantiation Helpers (Pages 1–4)
# ==============================================================================

def _apply_status_morph(
    fc: FigCraft,
    morph_id: int,
    state: str,
    *,
    scale: float = 1.0,
    color_override: str | None = None,
) -> None:
    fc.set_variant(morph_id, {"State": state})
    if scale != 1.0:
        fc.set_props(morph_id, {"width": 16.0 * scale, "height": 16.0 * scale})
    if scale != 1.0 or color_override is not None:
        bars = fc.children_by_name(morph_id)
        geom = STATUS_MORPH_STATES[state]
        for i in range(3):
            b_props: dict = {}
            if scale != 1.0:
                b_props["cornerRadius"] = geom[i][4] * scale
            if color_override is not None:
                b_props["fill"] = color_override
            if b_props:
                fc.set_props(bars[f"Bar {i + 1}"]["id"], b_props)


def place_pill(
    fc: FigCraft,
    fnd: Foundation,
    parent: int,
    x: float,
    y: float,
    width: float,
    *,
    seamless: bool,
    status_state: str = "Playing",
    status_color: str | None = None,
    title_text: str = "♪ Midnight City",
    timer_badge: tuple[str, str, str] | None = None,
    badge_opacity: float | None = None,
    badge_text_color: str = BTN_PRIMARY_TEXT,
    clock_text: str = "20:03",
    hud: tuple[str, float, str, str] | None = None,
    toggle_mode: str | None = None,
    pill_opacity: float = 1.0,
    name: str = "Pill Bar",
) -> int:
    style = "Seamless" if seamless else "Collapsed"
    pill_props: dict = {"width": width}
    if pill_opacity != 1.0:
        pill_props["opacity"] = pill_opacity
    pill_id = fc.instantiate(
        fnd.pill_bar,
        parent,
        x,
        y,
        name=name,
        variant={"Style": style},
        props=pill_props,
    )
    ch = fc.children_by_name(pill_id)

    if hud is not None or toggle_mode is not None:
        for amb in ("Status Morph", "Pill Title", "Pill Timer Badge", "Pill Clock"):
            fc.set_props(ch[amb]["id"], {"opacity": 0.0})
        hud_id = ch["Pill HUD"]["id"]
        if toggle_mode is not None:
            fc.set_variant(hud_id, {"Mode": toggle_mode})
            fc.set_props(hud_id, {"width": width, "height": 34, "opacity": 1.0})
            return pill_id

        assert hud is not None
        h_mode, h_pct, h_color, h_text = hud
        fc.set_variant(hud_id, {"Mode": h_mode})
        fc.set_props(hud_id, {"width": width, "height": 34, "opacity": 1.0})
        h_ch = fc.children_by_name(hud_id)
        track_w = max(40.0, width - 96.0)
        fill_w = max(2.0, round(track_w * h_pct, 1)) if h_pct > 0.0 else 2.0
        fc.set_props(h_ch["HUD Fill"]["id"], {"width": fill_w, "fill": h_color, "opacity": 1.0 if h_pct > 0.0 else 0.0})
        fc.set_props(h_ch["HUD Percent"]["id"], {"characters": h_text})
        return pill_id

    _apply_status_morph(fc, ch["Status Morph"]["id"], status_state, color_override=status_color)
    fc.set_props(ch["Pill Title"]["id"], {"characters": title_text})

    badge_id = ch["Pill Timer Badge"]["id"]
    if timer_badge is not None:
        b_text, b_bg, b_border = timer_badge
        b_op = 1.0 if badge_opacity is None else badge_opacity
        fc.set_props(badge_id, {"fill": b_bg, "stroke": b_border, "opacity": b_op})
        b_text_id = fc.children_by_name(badge_id)["Pill Timer Text"]["id"]
        fc.set_props(b_text_id, {"characters": b_text, "fill": badge_text_color})
    elif badge_opacity is not None:
        fc.set_props(badge_id, {"opacity": badge_opacity})

    if clock_text != "20:03":
        fc.set_props(ch["Pill Clock"]["id"], {"characters": clock_text})

    return pill_id


def place_media_card(
    fc: FigCraft,
    fnd: Foundation,
    parent: int,
    x: float,
    y: float,
    *,
    has_media: bool = True,
    show_clear_pill: bool = True,
    header_pill_text: str | None = None,
    card_fill: str = "#34D3990F",
    card_stroke: str = "#34D39959",
    card_opacity: float = 1.0,
    status_state: str = "Playing",
    status_opacity: float = 1.0,
    scrubber_hover: bool = False,
    play_glyph: str = "⏸",
) -> dict[str, int]:
    card_id = fc.instantiate(
        fnd.media_card,
        parent,
        x,
        y,
        name="Media Card",
        props={"fill": card_fill, "stroke": card_stroke, "opacity": card_opacity},
    )
    ch = fc.children_by_name(card_id)

    clear_pill_id = ch["Media Clear Pill"]["id"]
    fc.set_props(clear_pill_id, {"opacity": 1.0 if (has_media and show_clear_pill) else 0.0})
    if header_pill_text is not None:
        cp_txt = fc.children_by_name(clear_pill_id)["Media Clear Text"]["id"]
        fc.set_props(cp_txt, {"characters": header_pill_text})

    status_id = ch["Media Status"]["id"]
    _apply_status_morph(fc, status_id, status_state)
    if status_opacity != 1.0:
        fc.set_props(status_id, {"opacity": status_opacity})

    fc.set_props(ch["Album Art"]["id"], {"opacity": 1.0 if has_media else 0.0})
    fc.set_props(ch["Track Title"]["id"], {"opacity": 1.0 if has_media else 0.0})
    fc.set_props(ch["Track Artist"]["id"], {"opacity": 1.0 if has_media else 0.0})
    fc.set_props(ch["Empty Media"]["id"], {"opacity": 0.0 if has_media else 1.0})

    scrubber_id = ch["Scrubber"]["id"]
    if scrubber_hover:
        fc.set_variant(scrubber_id, {"State": "Hover"})
    fc.set_props(scrubber_id, {"opacity": 1.0 if has_media else 0.0})
    sc_children = fc.children_by_name(scrubber_id)
    scrubber_hit_id = sc_children["Scrubber Hit Target"]["id"]

    media_ui_op = 1.0 if has_media else 0.0
    for b_name in ("Btn Prev", "Btn PlayPause", "Btn Next"):
        fc.set_props(ch[b_name]["id"], {"opacity": media_ui_op})
    play_btn_id = ch["Btn PlayPause"]["id"]
    if play_glyph != "⏸":
        fc.set_props(fc.children_by_name(play_btn_id)["Label"]["id"], {"characters": play_glyph})

    return {
        "card": card_id,
        "clear_pill": clear_pill_id,
        "scrubber_hit": scrubber_hit_id,
        "play_btn": play_btn_id,
    }


def place_pomodoro_card(
    fc: FigCraft,
    fnd: Foundation,
    parent: int,
    x: float,
    y: float,
    *,
    name: str = "Pomodoro Card",
    card_stroke: str | None = None,
    card_opacity: float = 1.0,
    completed_dots: list[str] | None = None,
    focus_variant: str | None = "Primary",
    focus_override: tuple[str, str, str] | None = None,
    break_variant: str | None = "Ghost",
    break_override: tuple[str, str, str] | None = None,
    auto_on: bool = True,
    bar_color: str = DOT_RUNNING,
    bar_progress: float = 0.58,
    readout: str = "14:32",
    sub_text: str = "FOCUS",
    preset_text: str | None = None,
    primary_label: str = "Pause",
    primary_variant: str | None = "Primary",
    primary_override: tuple[str, str, str] | None = None,
    primary_focus_ring: bool = False,
) -> dict[str, int]:
    resolved_stroke = card_stroke if card_stroke is not None else ("#EF44447A" if bar_color == DOT_FINISHED else CARD_BORDER)
    card_id = fc.instantiate(
        fnd.pomodoro_card,
        parent,
        x,
        y,
        name=name,
        props={"stroke": resolved_stroke, "opacity": card_opacity},
    )
    ch = fc.children_by_name(card_id)

    if bar_color == DOT_BREAK:
        fc.set_props(ch["Ambient Glow Outer"]["id"], {"fill": "#2DD4BF0E"})
        fc.set_props(ch["Ambient Glow Inner"]["id"], {"fill": "#2DD4BF10"})
    elif bar_color == DOT_FINISHED:
        fc.set_props(ch["Ambient Glow Outer"]["id"], {"fill": "#EF444418"})
        fc.set_props(ch["Ambient Glow Inner"]["id"], {"fill": "#EF444424"})

    if completed_dots is not None:
        for i, dfill in enumerate(completed_dots):
            fc.set_props(ch[f"Session Dot {i + 1}"]["id"], {"fill": dfill})

    seg_ch = fc.children_by_name(ch["Segmented Phase"]["id"])
    btn_focus_id = seg_ch["Btn Focus"]["id"]
    resolved_focus_v = "Ghost" if focus_variant == "Default" else focus_variant
    if resolved_focus_v and resolved_focus_v != "Primary":
        fc.set_variant(btn_focus_id, {"Style": resolved_focus_v})
        fc.set_props(btn_focus_id, {"width": 45, "height": 18, "cornerRadius": 9})
        fc.set_props(
            fc.children_by_name(btn_focus_id)["Label"]["id"],
            {"fontSize": 10, "fontWeight": 700 if resolved_focus_v in ("Primary", "Break") else 600},
        )
    if focus_override:
        fc.set_props(btn_focus_id, {"fill": focus_override[0], "stroke": focus_override[1]})
        fc.set_props(fc.children_by_name(btn_focus_id)["Label"]["id"], {"fill": focus_override[2]})

    btn_break_id = seg_ch["Btn Break"]["id"]
    resolved_break_v = "Ghost" if break_variant == "Default" else break_variant
    if resolved_break_v and resolved_break_v != "Ghost":
        fc.set_variant(btn_break_id, {"Style": resolved_break_v})
        fc.set_props(btn_break_id, {"width": 45, "height": 18, "cornerRadius": 9})
        fc.set_props(
            fc.children_by_name(btn_break_id)["Label"]["id"],
            {"fontSize": 10, "fontWeight": 700 if resolved_break_v in ("Primary", "Break") else 600},
        )
    if break_override:
        fc.set_props(btn_break_id, {"fill": break_override[0], "stroke": break_override[1]})
        fc.set_props(fc.children_by_name(btn_break_id)["Label"]["id"], {"fill": break_override[2]})

    btn_auto_id = ch["Btn Auto"]["id"]
    if not auto_on:
        fc.set_variant(btn_auto_id, {"Style": "AutoOff"})
        fc.set_props(btn_auto_id, {"width": 44, "height": 22, "cornerRadius": 11})

    if readout != "14:32":
        fc.set_props(ch["Pomodoro Readout"]["id"], {"characters": readout})
    if sub_text != "FOCUS" or bar_color != DOT_RUNNING:
        sub_c = DOT_PAUSED if sub_text == "PAUSED" else bar_color
        fc.set_props(
            ch["Pomodoro Sub"]["id"],
            {
                "characters": sub_text,
                "fill": sub_c,
                "fontSize": 9,
            },
        )
    if preset_text is not None:
        fc.set_props(ch["Session Preset"]["id"], {"characters": preset_text})
    elif sub_text == "BREAK":
        fc.set_props(ch["Session Preset"]["id"], {"characters": "5m Break"})

    bar_id = ch["Pomodoro Bar"]["id"]
    if bar_color == DOT_FINISHED:
        bar_level = "Finished"
    elif bar_color == "#7FBCA8":
        bar_level = "Morph"
    elif bar_color == DOT_BREAK:
        bar_level = "BreakActive" if bar_progress < 0.99 else "Break"
    elif bar_progress >= 0.99:
        bar_level = "Full"
    elif bar_progress <= 0.05:
        bar_level = "Ending"
    else:
        bar_level = "Active"
    if bar_level != "Active":
        fc.set_variant(bar_id, {"Level": bar_level})
        fc.set_props(bar_id, {"width": 160, "height": 12})
    bar_ch = fc.children_by_name(bar_id)

    btn_primary_id = ch["Btn Primary Action"]["id"]
    if primary_variant and primary_variant != "Primary":
        fc.set_variant(btn_primary_id, {"Style": primary_variant})
        fc.set_props(btn_primary_id, {"width": 128, "height": 24, "cornerRadius": 12})
    if primary_override:
        fc.set_props(btn_primary_id, {"fill": primary_override[0], "stroke": primary_override[1]})
        fc.set_props(fc.children_by_name(btn_primary_id)["Label"]["id"], {"fill": primary_override[2]})
    if primary_label != "Pause":
        fc.set_props(fc.children_by_name(btn_primary_id)["Label"]["id"], {"characters": primary_label})
    if primary_focus_ring:
        fc.set_props(btn_primary_id, {"stroke": FOCUS_RING_BORDER, "strokeWeight": 2})

    return {
        "card": card_id,
        "bar_hit": bar_ch["Bar Hit Target"]["id"],
        "btn_focus": btn_focus_id,
        "btn_primary": btn_primary_id,
        "btn_reset": ch["Btn Reset"]["id"],
    }


def place_clipboard_card(
    fc: FigCraft,
    fnd: Foundation,
    parent: int,
    x: float,
    y: float,
    *,
    layout: str = "Default",
    show_toast: bool = True,
    card_opacity: float = 1.0,
    row_overrides: dict[str, tuple[str, float]] | None = None,
    clear_btn_style: str = "Default",
    clear_btn_label: str = "Clear",
) -> dict:
    """
    Instantiate `Clipboard Card` (`Layout=Default|BPinned|Empty`) preserving identity-based
    child names (`Clip Row · A`, `Clip Row · B`, `Clip Row · C`).
    """
    card_id = fc.instantiate(
        fnd.clipboard_card,
        parent,
        x,
        y,
        name="Clipboard Card",
        variant={"Layout": layout},
        props={"opacity": card_opacity},
    )
    ch = fc.children_by_name(card_id)
    if show_toast and layout != "Empty":
        fc.set_props(ch["Clipboard Toast"]["id"], {"opacity": 1.0})

    rows: dict[str, int] = {}
    pin_toggles: dict[str, int] = {}
    txt_by_name = {
        "Clip Row · A": "cargo test && cargo build",
        "Clip Row · B": "https://github.com/gtk-rs/gtk4-rs",
        "Clip Row · C": "gtk4::ApplicationWindow::builder()",
    }
    hint_by_layout = (
        {"Clip Row · B": "1", "Clip Row · A": "2", "Clip Row · C": "3"}
        if layout == "BPinned"
        else {"Clip Row · A": "1", "Clip Row · B": "2", "Clip Row · C": "3"}
    )
    for r_name in ("Clip Row · A", "Clip Row · B", "Clip Row · C"):
        rid = ch[r_name]["id"]
        rows[r_name] = rid
        if row_overrides and r_name in row_overrides:
            r_state, r_op = row_overrides[r_name]
            fc.set_variant(rid, {"State": r_state})
            fc.set_props(rid, {"opacity": r_op})
            rch = fc.children_by_name(rid)
            fc.set_props(fc.children_by_name(rch["Clip Key Hint"]["id"])["Label"]["id"], {"characters": hint_by_layout[r_name]})
            fc.set_props(rch["Clip Preview"]["id"], {"characters": txt_by_name[r_name]})
        else:
            rch = fc.children_by_name(rid)
        pin_toggles[r_name] = rch["Clip Pin Toggle"]["id"]

    btn_clear_id = ch["Btn Clear"]["id"]
    if clear_btn_style != "Default":
        fc.set_variant(btn_clear_id, {"Style": clear_btn_style})
        fc.set_props(btn_clear_id, {"width": 48, "height": 24})
    if clear_btn_label != "Clear":
        fc.set_props(fc.children_by_name(btn_clear_id)["Label"]["id"], {"characters": clear_btn_label})

    return {
        "card": card_id,
        "btn_clear": btn_clear_id,
        "rows": rows,
        "pin_toggles": pin_toggles,
    }


# ==============================================================================
# Page 2, 3, 4 Builders
# ==============================================================================

def draw_bento_shell(
    fc: FigCraft,
    fnd: Foundation,
    parent: int,
    x: float,
    y: float,
    name: str,
    active: bool,
    *,
    pinned: bool | None = None,
) -> int:
    is_pinned = active if pinned is None else pinned
    shell = fc.node(
        "frame",
        parent=parent,
        name=name,
        x=x,
        y=y,
        width=408,
        height=382,
        props={
            "fill": SHELL_BG,
            "stroke": SHELL_PINNED_BORDER if is_pinned else SHELL_BORDER,
            "strokeWeight": 1,
            "cornerRadius": 20,
            "clip": True,
        },
    )

    fc.instantiate(fnd.top_bar, shell, 11, 5, name="Top Bar", variant={"Pinned": "True" if is_pinned else "False"})

    place_media_card(
        fc,
        fnd,
        shell,
        11,
        37,
        has_media=active,
        show_clear_pill=active,
        header_pill_text="Spotify ⇄" if active else None,
        card_fill="#34D3990F" if active else CARD_BG,
        card_stroke="#34D3994D" if active else CARD_BORDER,
        status_state="Playing" if active else "DotIdle",
        status_opacity=1.0,
    )

    if active:
        place_pomodoro_card(
            fc,
            fnd,
            shell,
            215,
            37,
            auto_on=False,
            completed_dots=[DOT_RUNNING, DOT_RUNNING, "#FFFFFF29", "#FFFFFF29"],
        )
    else:
        place_pomodoro_card(
            fc,
            fnd,
            shell,
            215,
            37,
            auto_on=False,
            completed_dots=["#FFFFFF29"] * 4,
            bar_progress=1.0,
            readout="25:00",
            sub_text="FOCUS",
            primary_label="Start",
        )

    place_clipboard_card(
        fc,
        fnd,
        shell,
        11,
        221,
        layout="Default" if active else "Empty",
        show_toast=active,
        row_overrides={"Clip Row · A": ("Pinned", 1.0)} if active else None,
    )

    place_pill(
        fc,
        fnd,
        shell,
        0,
        0,
        408,
        seamless=True,
        status_state="Playing" if active else "DotIdle",
        title_text="♪ Midnight City" if active else "Notch",
        timer_badge=("14:32", "#F59E0B2E", "#F59E0B66") if active else None,
        pill_opacity=0.0,
        name="Pill Bar",
    )
    return shell


def build_page2_bento_hud(fc: FigCraft, fnd: Foundation) -> None:
    """Page 2: Bento HUD & Desktop Context (v0.4.1 Single Bento HUD 408×382)."""
    fc.command("page.add", {"name": "02 · Bento HUD"})
    fc.command("page.setBackground", {"color": CANVAS_BG})
    p2 = fc.node(
        "frame",
        name="Bento HUD & Desktop Context",
        x=0,
        y=0,
        width=1720,
        height=760,
        props={"fill": CANVAS_BG},
    )

    desktop = fc.node(
        "frame",
        parent=p2,
        name="X11 Desktop (1120×560 Preview)",
        x=40,
        y=40,
        width=1120,
        height=560,
        props={
            "fill": DESKTOP_BG,
            "stroke": SHELL_BORDER,
            "strokeWeight": 1,
            "cornerRadius": 12,
        },
    )
    draw_bento_shell(fc, fnd, desktop, (1120 - 408) / 2, 6, "Bento HUD · Active (Pinned)", active=True, pinned=True)
    fc.node(
        "text",
        parent=desktop,
        name="v0.4.1 Home Note",
        x=160,
        y=404,
        width=800,
        height=36,
        text="v0.4.1 · Single Bento HUD (408×382 outer · 406×380 inner · r=20) — 4px top + 32px Top Bar (y=5..37) + 336px Bento (y=37..373) + 8px bottom\nTop Bar: Left 28×28 Pin toggle (quiet 1px amber border + active icon) · Right Battery, Wi-Fi, Bluetooth, 1px hairline, SNI Tray (3 or 2+N)",
        props={"fill": TEXT_MUTED, "fontSize": 11, "textAlign": "center"},
    )

    fc.node("text", parent=p2, x=1220, y=40, width=408, height=20, text="Empty / Idle Bento HUD (408×382 · Unpinned)", props={"fill": TEXT_MUTED, "fontSize": 13, "fontWeight": 600})
    draw_bento_shell(fc, fnd, p2, 1220, 72, "Bento HUD · Idle", active=False, pinned=False)
    fc.node(
        "text",
        parent=p2,
        name="v0.4.1 Idle Note",
        x=1220,
        y=470,
        width=408,
        height=32,
        text="Top Bar (11,5 386×32) · Media (11,37 196×176) · Pomodoro (215,37 182×176) · Clipboard (11,221 386×152)\nZero detail pages · Zero 16px PINNED strip · Zero whitespace click-to-pin",
        props={"fill": TEXT_DIM, "fontSize": 10},
    )

    # Single-level Quick Settings Popovers (Battery · Wi-Fi · Bluetooth)
    fc.node("text", parent=p2, x=40, y=616, width=900, height=20, text="Top Bar Single-Level Popovers (GNOME Quick Settings Style · Closed on Collapse / Fullscreen / Esc)", props={"fill": TEXT_BRIGHT, "fontSize": 13, "fontWeight": 700})
    for idx, ptype in enumerate(("Battery", "Wi-Fi", "Bluetooth")):
        fc.instantiate(fnd.system_popover, p2, 40 + idx * 252, 628, name=f"{ptype} Popover", variant={"Type": ptype})

    # Dropzone / File Shelf Card (386×152 · Shares bottom Bento slot via Clipboard | Shelf pill)
    fc.node("text", parent=p2, x=820, y=598, width=480, height=20, text="Dropzone / File Shelf (386×152 · Bottom Bento Toggle + Drag-Over Auto-Switch)", props={"fill": TEXT_BRIGHT, "fontSize": 13, "fontWeight": 700})

    # Quick Controls Popover Preview (248×172 · Volume, Brightness, Audio Output Switcher)
    fc.node("text", parent=p2, x=1228, y=598, width=360, height=20, text="Quick Controls Popover (Volume · Brightness · Output)", props={"fill": TEXT_BRIGHT, "fontSize": 13, "fontWeight": 700})
    ctrl_pop = fc.node("frame", parent=p2, name="Controls Popover", x=1228, y=628, width=248, height=176, props={"fill": "#141720F5", "stroke": "#FFFFFF14", "strokeWeight": 1, "cornerRadius": 16})
    fc.node("text", parent=ctrl_pop, name="Ctrl Title", x=14, y=14, width=110, height=14, text="CONTROLS", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700, "letterSpacing": 0.8})
    fc.node("frame", parent=ctrl_pop, name="Awake Pill", x=170, y=12, width=64, height=18, props={"fill": "#F59E0B24", "stroke": "#F59E0B59", "strokeWeight": 1, "cornerRadius": 999})
    fc.node("text", parent=ctrl_pop, name="Awake Text", x=170, y=15, width=64, height=12, text="Awake", props={"fill": BTN_PRIMARY_TEXT, "fontSize": 9, "fontWeight": 700, "textAlign": "center"})
    # Volume slider
    fc.node("text", parent=ctrl_pop, name="Vol Icon", x=14, y=42, width=16, height=14, text="V", props={"fill": DOT_MINT, "fontSize": 10, "fontWeight": 700})
    fc.node("frame", parent=ctrl_pop, name="Vol Track", x=36, y=46, width=158, height=6, props={"fill": "#FFFFFF17", "cornerRadius": 999})
    fc.node("frame", parent=ctrl_pop, name="Vol Fill", x=36, y=46, width=104, height=6, props={"fill": DOT_MINT, "cornerRadius": 999})
    fc.node("ellipse", parent=ctrl_pop, name="Vol Knob", x=134, y=43, width=12, height=12, props={"fill": TEXT_BRIGHT})
    fc.node("text", parent=ctrl_pop, name="Vol Pct", x=200, y=42, width=34, height=14, text="65%", props={"fill": TEXT_BRIGHT, "fontSize": 10, "fontWeight": 700, "textAlign": "right"})
    # Brightness slider
    fc.node("text", parent=ctrl_pop, name="Bri Icon", x=14, y=68, width=16, height=14, text="B", props={"fill": DOT_RUNNING, "fontSize": 10, "fontWeight": 700})
    fc.node("frame", parent=ctrl_pop, name="Bri Track", x=36, y=72, width=158, height=6, props={"fill": "#FFFFFF17", "cornerRadius": 999})
    fc.node("frame", parent=ctrl_pop, name="Bri Fill", x=36, y=72, width=126, height=6, props={"fill": DOT_RUNNING, "cornerRadius": 999})
    fc.node("ellipse", parent=ctrl_pop, name="Bri Knob", x=156, y=69, width=12, height=12, props={"fill": TEXT_BRIGHT})
    fc.node("text", parent=ctrl_pop, name="Bri Pct", x=200, y=68, width=34, height=14, text="80%", props={"fill": TEXT_BRIGHT, "fontSize": 10, "fontWeight": 700, "textAlign": "right"})
    # Output switcher
    fc.node("text", parent=ctrl_pop, name="Out Label", x=14, y=94, width=100, height=12, text="OUTPUT", props={"fill": TEXT_MUTED, "fontSize": 9, "fontWeight": 700, "letterSpacing": 0.8})
    fc.node("frame", parent=ctrl_pop, name="Sink 1", x=14, y=110, width=220, height=26, props={"fill": "#34D3991A", "stroke": "#34D39947", "strokeWeight": 1, "cornerRadius": 9})
    fc.node("ellipse", parent=ctrl_pop, name="Sink 1 Dot", x=23, y=120, width=6, height=6, props={"fill": DOT_MINT})
    fc.node("text", parent=ctrl_pop, name="Sink 1 Name", x=36, y=116, width=188, height=14, text="Sony WH-1000XM5", props={"fill": TEXT_BRIGHT, "fontSize": 10, "fontWeight": 600})
    fc.node("frame", parent=ctrl_pop, name="Sink 2", x=14, y=140, width=220, height=26, props={"fill": "#FFFFFF08", "stroke": "#FFFFFF12", "strokeWeight": 1, "cornerRadius": 9})
    fc.node("text", parent=ctrl_pop, name="Sink 2 Name", x=36, y=146, width=188, height=14, text="Built-in Audio Analog", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 600})

    # Upcoming Calendar Popover Preview (248×152)
    fc.node("text", parent=p2, x=1500, y=598, width=280, height=20, text="Upcoming Calendar Popover", props={"fill": TEXT_BRIGHT, "fontSize": 13, "fontWeight": 700})
    cal_pop = fc.node("frame", parent=p2, name="Calendar Popover", x=1500, y=628, width=248, height=152, props={"fill": "#141720F5", "stroke": "#FFFFFF14", "strokeWeight": 1, "cornerRadius": 16})
    fc.node("text", parent=cal_pop, name="Cal Title", x=14, y=14, width=110, height=14, text="UPCOMING", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700, "letterSpacing": 0.8})
    fc.node("frame", parent=cal_pop, name="Soon Pill", x=170, y=12, width=64, height=18, props={"fill": "#60A5FA1F", "stroke": "#60A5FA4D", "strokeWeight": 1, "cornerRadius": 999})
    fc.node("text", parent=cal_pop, name="Soon Text", x=170, y=15, width=64, height=12, text="In 12m", props={"fill": "#93C5FD", "fontSize": 9, "fontWeight": 700, "textAlign": "center"})
    cal_rows = [
        ("14:30", "Design Sync", True, 44),
        ("16:00", "Sprint Review", False, 82),
        ("17:30", "1:1 Catchup", False, 116),
    ]
    for ctime, ctitle, soon, cy in cal_rows:
        fc.node("frame", parent=cal_pop, name=f"Cal Row {ctime}", x=14, y=cy, width=220, height=30, props={"fill": "#60A5FA1A" if soon else "#FFFFFF08", "stroke": "#60A5FA47" if soon else "#FFFFFF12", "strokeWeight": 1, "cornerRadius": 9})
        fc.node("text", parent=cal_pop, name=f"Cal Time {ctime}", x=24, y=cy + 8, width=38, height=14, text=ctime, props={"fill": "#93C5FD" if soon else TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
        fc.node("text", parent=cal_pop, name=f"Cal Title {ctime}", x=66, y=cy + 8, width=158, height=14, text=ctitle, props={"fill": TEXT_BRIGHT if soon else TEXT_MUTED, "fontSize": 11, "fontWeight": 600})
    shelf_card = fc.node(
        "frame",
        parent=p2,
        name="Shelf Card Preview",
        x=820,
        y=628,
        width=386,
        height=152,
        props={"fill": CARD_BG, "stroke": CARD_BORDER, "strokeWeight": 1, "cornerRadius": 14},
    )
    seg = fc.node("frame", parent=shelf_card, name="Header Segmented", x=10, y=8, width=140, height=24, props={"fill": "#FFFFFF0A", "stroke": "#FFFFFF14", "strokeWeight": 1, "cornerRadius": 999})
    fc.node("text", parent=seg, name="Tab Clip", x=4, y=6, width=64, height=12, text="Clipboard", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700, "textAlign": "center"})
    fc.node("frame", parent=seg, name="Tab Shelf Active", x=70, y=2, width=68, height=20, props={"fill": "#34D39926", "stroke": "#34D39959", "strokeWeight": 1, "cornerRadius": 999})
    fc.node("text", parent=seg, name="Tab Shelf Text", x=70, y=6, width=68, height=12, text="Shelf · 2", props={"fill": DOT_MINT, "fontSize": 10, "fontWeight": 700, "textAlign": "center"})
    fc.node("frame", parent=shelf_card, name="Clear Shelf", x=312, y=8, width=64, height=24, props={"fill": "#FFFFFF0F", "stroke": "#FFFFFF1A", "strokeWeight": 1, "cornerRadius": 999})
    fc.node("text", parent=shelf_card, name="Clear Shelf Text", x=312, y=14, width=64, height=12, text="Clear", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 600, "textAlign": "center"})
    shelf_rows = [
        ("PNG", "screenshot-hud.png", "148 KB", 40),
        ("PDF", "architecture-spec.pdf", "1.2 MB", 76),
    ]
    for badge, fname, fsize, ry in shelf_rows:
        srow = fc.node("frame", parent=shelf_card, name=f"Shelf Row {badge}", x=10, y=ry, width=364, height=32, props={"fill": "#FFFFFF0A", "stroke": "#FFFFFF14", "strokeWeight": 1, "cornerRadius": 10})
        fc.node("frame", parent=srow, name="Ext Pill", x=8, y=7, width=32, height=18, props={"fill": "#34D3991F", "stroke": "#34D39947", "strokeWeight": 1, "cornerRadius": 6})
        fc.node("text", parent=srow, name="Ext Text", x=8, y=10, width=32, height=12, text=badge, props={"fill": DOT_MINT, "fontSize": 9, "fontWeight": 700, "textAlign": "center"})
        fc.node("text", parent=srow, name="File Name", x=48, y=9, width=196, height=14, text=fname, props={"fill": TEXT_BRIGHT, "fontSize": 11, "fontWeight": 600})
        fc.node("text", parent=srow, name="File Size", x=246, y=10, width=48, height=12, text=fsize, props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "right"})
        fc.node("frame", parent=srow, name="Copy Path", x=302, y=6, width=26, height=20, props={"fill": "#FFFFFF0D", "stroke": "#FFFFFF17", "strokeWeight": 1, "cornerRadius": 6})
        fc.node("text", parent=srow, name="Copy Text", x=302, y=9, width=26, height=12, text="Cp", props={"fill": TEXT_MUTED, "fontSize": 9, "fontWeight": 700, "textAlign": "center"})
        fc.node("frame", parent=srow, name="Remove", x=332, y=6, width=24, height=20, props={"fill": "#00000000", "cornerRadius": 6})
        fc.node("text", parent=srow, name="Remove Text", x=332, y=9, width=24, height=12, text="×", props={"fill": TEXT_MUTED, "fontSize": 12, "textAlign": "center"})
    fc.node("frame", parent=shelf_card, name="Dropzone Hint", x=10, y=114, width=364, height=28, props={"fill": "#FFFFFF05", "stroke": "#FFFFFF1F", "strokeWeight": 1, "cornerRadius": 9})
    fc.node("text", parent=shelf_card, name="Dropzone Hint Text", x=10, y=121, width=364, height=14, text="Drag files here to hold · Drag rows out to any app", props={"fill": TEXT_DIM, "fontSize": 10, "textAlign": "center"})


def build_page3_pomodoro_concept(fc: FigCraft, fnd: Foundation) -> None:
    """Page 3: Approved Concept B (Raycast Linear Bar) State Matrix & Full Bento HUD Preview."""
    fc.command("page.add", {"name": "03 · Pomodoro Redesign Concept"})
    fc.command("page.setBackground", {"color": CANVAS_BG})
    p3 = fc.node(
        "frame",
        name="Pomodoro Redesign Concept",
        x=0,
        y=0,
        width=1260,
        height=640,
        props={"fill": CANVAS_BG},
    )
    fc.node(
        "text",
        parent=p3,
        x=40,
        y=32,
        width=980,
        height=28,
        text="Pomodoro Bento Redesign — Concept B (Raycast Linear Bar · Segmented Phase · Capsule Dock)",
        props={"fill": TEXT_BRIGHT, "fontSize": 18, "fontWeight": 700},
    )

    card_specs = [
        (
            "1. Focus Active (Click Bar = Pause)",
            "Pomodoro · Focus",
            40,
            dict(
                auto_on=False,
                completed_dots=[DOT_RUNNING, DOT_RUNNING, "#FFFFFF29", "#FFFFFF29"],
                bar_color=DOT_RUNNING,
                bar_progress=0.58,
                readout="14:32",
                sub_text="FOCUS",
                primary_label="Pause",
            ),
        ),
        (
            "2. Finished → 1-Click Break",
            "Pomodoro · Finished",
            250,
            dict(
                card_stroke="#EF44447A",
                auto_on=False,
                completed_dots=[DOT_RUNNING, DOT_RUNNING, DOT_RUNNING, "#FFFFFF29"],
                bar_color=DOT_FINISHED,
                bar_progress=0.0,
                readout="00:00",
                sub_text="DONE!",
                primary_label="Start 5m Break",
            ),
        ),
        (
            "3. Break Active (Teal Bar)",
            "Pomodoro · Break",
            460,
            dict(
                auto_on=True,
                completed_dots=[DOT_RUNNING, DOT_RUNNING, DOT_RUNNING, "#FFFFFF29"],
                focus_variant="Ghost",
                break_variant="Break",
                bar_color=DOT_BREAK,
                bar_progress=0.86,
                readout="04:18",
                sub_text="BREAK",
                primary_label="Pause",
                primary_variant="Break",
            ),
        ),
    ]
    for label, card_name, cx, cfg in card_specs:
        fc.node("text", parent=p3, x=cx, y=80, width=204, height=16, text=label, props={"fill": TEXT_MUTED, "fontSize": 11, "fontWeight": 600})
        place_pomodoro_card(fc, fnd, p3, cx, 104, name=card_name, **cfg)

    fc.node("text", parent=p3, x=720, y=80, width=408, height=16, text="Full Bento HUD Preview (408×382 · Pinned)", props={"fill": TEXT_MUTED, "fontSize": 11, "fontWeight": 600})
    preview = fc.node(
        "frame",
        parent=p3,
        name="Bento HUD · Pomodoro Concept",
        x=720,
        y=104,
        width=408,
        height=382,
        props={"fill": SHELL_BG, "stroke": SHELL_PINNED_BORDER, "strokeWeight": 1, "cornerRadius": 20, "clip": True},
    )
    fc.instantiate(fnd.top_bar, preview, 11, 5, name="Top Bar", variant={"Pinned": "True"})
    place_media_card(fc, fnd, preview, 11, 37, has_media=True, show_clear_pill=True, header_pill_text="Spotify ⇄", card_fill="#34D3990F", card_stroke="#34D3994D")
    place_pomodoro_card(fc, fnd, preview, 215, 37, name="Pomodoro · Focus", auto_on=True, completed_dots=[DOT_RUNNING, DOT_RUNNING, "#FFFFFF29", "#FFFFFF29"])
    place_clipboard_card(fc, fnd, preview, 11, 221, layout="Default", show_toast=False, row_overrides={"Clip Row · A": ("Pinned", 1.0)})
    place_pill(
        fc,
        fnd,
        preview,
        0,
        0,
        408,
        seamless=True,
        status_state="Playing",
        title_text="♪ Midnight City",
        timer_badge=("14:32", "#F59E0B2E", "#F59E0B66"),
        pill_opacity=0.0,
        name="Pill Bar",
    )


def create_proto_screen(fc: FigCraft, name: str, x: float, y: float) -> int:
    """Create a top-level 460x440 prototype screen frame on Page 4."""
    return fc.node(
        "frame",
        name=name,
        x=x,
        y=y,
        width=460,
        height=440,
        props={"fill": PROTO_SCREEN_BG, "clip": True},
    )


def _add_flow_captions(
    fc: FigCraft,
    frame_name: str,
    caption: str,
    spec_note: str,
    sx: float,
    sy: float,
) -> None:
    fc.node(
        "text",
        name=f"Caption · {frame_name}",
        x=sx,
        y=sy - 22,
        width=460,
        height=16,
        text=caption,
        props={"fill": TEXT_MUTED, "fontSize": 11, "fontWeight": 600},
    )
    fc.node(
        "text",
        name=f"Spec · {frame_name}",
        x=sx,
        y=sy + 448,
        width=460,
        height=30,
        text=spec_note,
        props={"fill": TEXT_DIM, "fontSize": 10},
    )


def build_page4_motion_prototype(fc: FigCraft, fnd: Foundation) -> None:
    """Page 4: Hero Macro Morph Showcase (Flow H) + Complete Motion Flows A–G."""
    fc.command("page.add", {"name": "04 · Motion & Transition Storyboards"})
    fc.command("page.setBackground", {"color": CANVAS_BG})
    fc.command(
        "proto.settings",
        {"device": "Custom size", "width": 460, "height": 440, "background": PROTO_SCREEN_BG},
    )

    fc.node(
        "text",
        name="Page Title",
        x=40,
        y=20,
        width=1200,
        height=28,
        text="Notch — Single-Object Motion Continuity & Transition Storyboards (Flows H + A–I)",
        props={"fill": TEXT_BRIGHT, "fontSize": 20, "fontWeight": 700},
    )
    fc.node(
        "text",
        name="Page Subtitle",
        x=40,
        y=50,
        width=1500,
        height=18,
        text="9 Playable Flows · Custom 460×440 · Object Permanence (1 object reforming into another) via Page 1 Foundation Components",
        props={"fill": TEXT_MUTED, "fontSize": 12},
    )

    # ------------------------------------------------------------------
    # Flow H · Object Morph Continuity (6x Macro Hero Strip)
    # ------------------------------------------------------------------
    row_y = 86
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow H Header",
        x=40,
        y=row_y,
        width=2100,
        height=18,
        text="Flow H · Object Morph Continuity (6× Macro Hero): Playing (3 Bars) → Converging (120ms) → Paused Dot (1 Circle) → Idle Dot → Blooming Back (Spring)",
        props={"fill": DOT_MINT, "fontSize": 13, "fontWeight": 700},
    )

    flow_h_specs = [
        (
            "Flow H · 1. Playing (3 Bars)",
            "1. Playing · 3 Bars + Collapsed Thumb (Click / Space → Morph)",
            "Status Morph 6× (96×96): Bar 1/2/3 spread (x=9,39,69) · Scrubber 2×: thumb 6×6 op=0 at tip",
            40, "Playing", "PLAYING · #34D399 · 3 BARS", DOT_MINT, False, "B1(18×48) B2(18×78) B3(18×36)",
        ),
        (
            "Flow H · 2. Converging",
            "2. Converging (t = 120ms · Bars Pull Inward + Thumb Blooms)",
            "Bar 1/2/3 pull to center (x=27,33,45 r=12..15) · Scrubber Hover blooms thumb 6×6→20×20",
            540, "Converging", "CONVERGING · #4CB7CB · t=120ms", DOT_CONVERGING, True, "B1(24×42) B2(30×54) B3(24×36)",
        ),
        (
            "Flow H · 3. Paused Dot",
            "3. Paused Dot · Single 7×7 Circle (Click / 1s → Idle Dot)",
            "Bar 1 & 3 collapse into center (op=0) · Bar 2 reforms into 1 blue circle (42×42 r=21 #60A5FA)",
            1040, "DotPaused", "PAUSED · #60A5FA · 1 CIRCLE", DOT_PAUSED, True, "B1/B3(op=0) · B2(42×42 r=21)",
        ),
        (
            "Flow H · 4. Idle Dot",
            "4. Idle Dot · Slate Circle (Click / Space → Bloom to Playing)",
            "1 object remains: Bar 2 shifts #60A5FA→#64748B · Scrubber thumb retracts back into fill tip",
            1540, "DotIdle", "IDLE · #64748B · 1 CIRCLE", DOT_IDLE, False, "B1/B3(op=0) · B2(42×42 r=21)",
        ),
        (
            "Flow H · 5. Blooming",
            "5. Blooming Outward (t = 120ms → Spring Settle to Playing)",
            "1 dot expands back into 3 bars (Bar 1/3 op 0→0.75→1) · customSpring(280, 26) settle",
            2040, "Converging", "BLOOMING · #4CB7CB → #34D399", DOT_CONVERGING, False, "B1(24×42) B2(30×54) B3(24×36)",
        ),
    ]
    h_screens: dict[str, int] = {}
    h_morph_cards: dict[str, int] = {}
    h_scrub_cards: dict[str, int] = {}

    for frame_name, caption, spec_note, sx, sm_state, badge_lbl, badge_c, sc_hover, dim_note in flow_h_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)

        # Top Macro Card: Status Morph 6x
        top_card = fc.node(
            "frame",
            parent=screen,
            name="Macro Status Card",
            x=26,
            y=18,
            width=408,
            height=204,
            props={"fill": SHELL_BG, "stroke": CARD_BORDER, "strokeWeight": 1, "cornerRadius": 16},
        )
        fc.node("text", parent=top_card, name="Macro Title", x=14, y=12, width=220, height=14, text="STATUS MORPH (6× MACRO · 16×16 → 96×96)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
        pill_tag = fc.node(
            "frame",
            parent=top_card,
            name="Macro State Tag",
            x=218,
            y=10,
            width=176,
            height=18,
            props={"fill": "#FFFFFF0F", "stroke": badge_c, "strokeWeight": 1, "cornerRadius": 999},
        )
        fc.node("text", parent=pill_tag, name="Macro State Label", x=0, y=3, width=176, height=12, text=badge_lbl, props={"fill": badge_c, "fontSize": 9, "fontWeight": 700, "textAlign": "center"})

        morph_id = fc.instantiate(fnd.status_morph, top_card, 156, 52, name="Status Morph 6x")
        _apply_status_morph(fc, morph_id, sm_state, scale=6.0)
        fc.node("text", parent=top_card, name="Macro Geometry Note", x=14, y=176, width=380, height=14, text=dim_note, props={"fill": TEXT_DIM, "fontSize": 10, "textAlign": "center"})

        # Bottom Macro Card: Scrubber Bloom 2x
        bot_card = fc.node(
            "frame",
            parent=screen,
            name="Macro Scrubber Card",
            x=26,
            y=234,
            width=408,
            height=186,
            props={"fill": SHELL_BG, "stroke": CARD_BORDER, "strokeWeight": 1, "cornerRadius": 16},
        )
        fc.node("text", parent=bot_card, name="Scrubber Macro Title", x=14, y=12, width=380, height=14, text="SCRUBBER BLOOM (2× MACRO · 176×34 → 352×68)", props={"fill": TEXT_MUTED, "fontSize": 10, "fontWeight": 700})
        sc_id = fc.instantiate(
            fnd.scrubber,
            bot_card,
            28,
            64,
            name="Scrubber 2x",
            variant={"State": "Hover" if sc_hover else "Default"},
            props={"width": 352, "height": 68},
        )
        sc_ch = fc.children_by_name(sc_id)
        sc_r = 5.0 if sc_hover else 3.0
        fc.set_props(sc_ch["Scrubber Track"]["id"], {"cornerRadius": sc_r})
        fc.set_props(sc_ch["Scrubber Fill"]["id"], {"cornerRadius": sc_r})
        fc.set_props(sc_ch["Pos Time"]["id"], {"fontSize": 16})
        fc.set_props(sc_ch["Dur Time"]["id"], {"fontSize": 16})
        fc.node(
            "text",
            parent=bot_card,
            name="Scrubber Note",
            x=14,
            y=156,
            width=380,
            height=14,
            text="Thumb bloomed (20×20 r=10 op=1) · track 10px" if sc_hover else "Thumb collapsed inside fill tip (6×6 op=0) · track 6px",
            props={"fill": TEXT_DIM, "fontSize": 10, "textAlign": "center"},
        )

        h_screens[frame_name] = screen
        h_morph_cards[frame_name] = top_card
        h_scrub_cards[frame_name] = bot_card

    fc.flow_add(h_screens["Flow H · 1. Playing (3 Bars)"], "Flow H · Object Morph Continuity (6× Macro)")
    fc.interact(h_morph_cards["Flow H · 1. Playing (3 Bars)"], {"type": "onClick"}, h_screens["Flow H · 2. Converging"], 120, "easeOut")
    fc.interact(h_scrub_cards["Flow H · 1. Playing (3 Bars)"], {"type": "mouseEnter"}, h_screens["Flow H · 2. Converging"], 150, "easeOut")
    fc.interact(h_screens["Flow H · 1. Playing (3 Bars)"], {"type": "keyPress", "key": "Space"}, h_screens["Flow H · 2. Converging"], 120, "easeOut")
    fc.interact(h_screens["Flow H · 2. Converging"], {"type": "afterDelay", "ms": 140}, h_screens["Flow H · 3. Paused Dot"], 160, SPRING_360)
    fc.interact(h_morph_cards["Flow H · 3. Paused Dot"], {"type": "onClick"}, h_screens["Flow H · 4. Idle Dot"], 220, "easeOut")
    fc.interact(h_screens["Flow H · 3. Paused Dot"], {"type": "afterDelay", "ms": 1000}, h_screens["Flow H · 4. Idle Dot"], 220, "easeOut")
    fc.interact(h_morph_cards["Flow H · 4. Idle Dot"], {"type": "onClick"}, h_screens["Flow H · 5. Blooming"], 120, "easeOut")
    fc.interact(h_screens["Flow H · 4. Idle Dot"], {"type": "keyPress", "key": "Space"}, h_screens["Flow H · 5. Blooming"], 120, "easeOut")
    fc.interact(h_screens["Flow H · 5. Blooming"], {"type": "afterDelay", "ms": 140}, h_screens["Flow H · 1. Playing (3 Bars)"], 180, SPRING_360)

    # ------------------------------------------------------------------
    # Flow A · Media States (Expanded)
    # ------------------------------------------------------------------
    row_y = 656
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow A Header",
        x=40,
        y=row_y,
        width=2000,
        height=18,
        text="Flow A · Media States (Expanded 408×382): Playing ↔ Scrubber Bloom (150ms) → Converging (120ms) → Paused Dot (180ms) → Idle Dot / Empty (300ms)",
        props={"fill": DOT_MINT, "fontSize": 13, "fontWeight": 700},
    )

    flow_a_specs = [
        ("Flow A · 1. Playing", "1. Playing (Flow Start · Hover Scrubber or Click ⏸)", "Status Morph=Playing (Media Card · Pill Bar hidden) · Scrubber thumb collapsed at fill tip", 40),
        ("Flow A · 1b. Scrubber Hover", "1b. Scrubber Bloom (mouseEnter 150ms · mouseLeave → 1)", "Concentric thumb blooms 3×3→10×10 out of fill tip · track 3→5px (damp 20s⁻¹)", 540),
        ("Flow A · 2. Settling", "2. Converging Morph (t = 120ms · afterDelay 180ms → Paused)", "Single-object reform: 3 bars pull inward & round (#34D399→#4CB7CB) in Media Card", 1040),
        ("Flow A · 3. Paused", "3. Paused Dot (Click ▶ → Playing · Click Clear × → Empty)", "Bar 2 reforms into single 7×7 blue dot (#60A5FA) while Bar 1 & 3 collapse into center (op=0)", 1540),
        ("Flow A · 4. Empty", "4. Empty Media Emblem (Click Card or press Space → Playing)", "DotIdle (#64748B) stays anchored · Active UI→0 & Empty Emblem→1 (14s⁻¹) · 0px shift", 2040),
    ]
    a_screens: dict[str, int] = {}
    a_widgets: dict[str, dict[str, int]] = {}

    for frame_name, caption, spec_note, sx in flow_a_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)
        shell = fc.node(
            "frame",
            parent=screen,
            name="Notch Shell",
            x=26,
            y=12,
            width=408,
            height=382,
            props={"fill": SHELL_BG, "stroke": SHELL_PINNED_BORDER, "strokeWeight": 1, "cornerRadius": 20, "clip": True},
        )
        fc.instantiate(fnd.top_bar, shell, 11, 5, name="Top Bar", variant={"Pinned": "True"})

        is_playing = frame_name in ("Flow A · 1. Playing", "Flow A · 1b. Scrubber Hover")
        is_hover = frame_name == "Flow A · 1b. Scrubber Hover"
        is_settling = frame_name == "Flow A · 2. Settling"
        is_paused = frame_name == "Flow A · 3. Paused"
        is_empty = frame_name == "Flow A · 4. Empty"

        if is_playing:
            sm_state, card_fill, card_stroke, play_glyph = "Playing", "#34D3990F", "#34D39959", "⏸"
        elif is_settling:
            sm_state, card_fill, card_stroke, play_glyph = "Converging", "#34D39908", "#34D39926", "▶"
        elif is_paused:
            sm_state, card_fill, card_stroke, play_glyph = "DotPaused", CARD_BG, CARD_BORDER, "▶"
        else:
            sm_state, card_fill, card_stroke, play_glyph = "DotIdle", CARD_BG, CARD_BORDER, "▶"

        m_refs = place_media_card(
            fc,
            fnd,
            shell,
            11,
            37,
            has_media=not is_empty,
            show_clear_pill=True,
            header_pill_text="Spotify ⇄",
            card_fill=card_fill,
            card_stroke=card_stroke,
            status_state=sm_state,
            scrubber_hover=is_hover,
            play_glyph=play_glyph,
        )
        place_pomodoro_card(fc, fnd, shell, 215, 37)
        place_clipboard_card(fc, fnd, shell, 11, 221, layout="Default", show_toast=True, row_overrides={"Clip Row · A": ("Pinned", 1.0)})
        place_pill(
            fc,
            fnd,
            shell,
            0,
            0,
            408,
            seamless=True,
            status_state=sm_state,
            title_text="Notch" if is_empty else "♪ Midnight City",
            timer_badge=("14:32", "#F59E0B2E", "#F59E0B66"),
            badge_opacity=1.0,
            pill_opacity=0.0,
        )

        a_screens[frame_name] = screen
        a_widgets[frame_name] = m_refs

    fc.flow_add(a_screens["Flow A · 1. Playing"], "Flow A · Media States")
    fc.interact(a_widgets["Flow A · 1. Playing"]["play_btn"], {"type": "onClick"}, a_screens["Flow A · 2. Settling"], 120, "easeOut")
    fc.interact(a_widgets["Flow A · 1. Playing"]["scrubber_hit"], {"type": "mouseEnter"}, a_screens["Flow A · 1b. Scrubber Hover"], 150, "easeOut")
    fc.interact(a_widgets["Flow A · 1b. Scrubber Hover"]["scrubber_hit"], {"type": "mouseLeave"}, a_screens["Flow A · 1. Playing"], 150, "easeOut")
    fc.interact(a_widgets["Flow A · 1b. Scrubber Hover"]["play_btn"], {"type": "onClick"}, a_screens["Flow A · 2. Settling"], 120, "easeOut")
    fc.interact(a_screens["Flow A · 2. Settling"], {"type": "afterDelay", "ms": 180}, a_screens["Flow A · 3. Paused"], 180, "easeOut")
    fc.interact(a_widgets["Flow A · 3. Paused"]["play_btn"], {"type": "onClick"}, a_screens["Flow A · 1. Playing"], 260, SPRING_360)
    fc.interact(a_widgets["Flow A · 3. Paused"]["clear_pill"], {"type": "onClick"}, a_screens["Flow A · 4. Empty"], 300, "easeOut")
    fc.interact(a_widgets["Flow A · 4. Empty"]["card"], {"type": "onClick"}, a_screens["Flow A · 1. Playing"], 300, SPRING_360)
    fc.interact(a_screens["Flow A · 4. Empty"], {"type": "keyPress", "key": "Space"}, a_screens["Flow A · 1. Playing"], 300, SPRING_360)

    # ------------------------------------------------------------------
    # Flow B · Shell Expand, Pin & Collapse
    # ------------------------------------------------------------------
    row_y = 1226
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow B Header",
        x=40,
        y=row_y,
        width=2100,
        height=18,
        text="Flow B · v0.4.1 Shell Morph, Pin & Collapse: Collapsed (224×34 r=17) → Cross-Morph Opening (302×174) → Expanded Hover (408×382 r=20) → Pinned → Collapsing",
        props={"fill": DOT_RUNNING, "fontSize": 13, "fontWeight": 700},
    )

    flow_b_specs = [
        ("Flow B · 1. Collapsed Idle", "1. Collapsed Idle (224×34 · r=17 · Hover 220ms or Click / Press N)", "1 persistent Notch Shell (224×34 r=17) · Pill Bar op=1.0 · Expanded Body op=0.0 · SpringState(280,26)", 40, 224, 34, 17, 118, SHELL_BORDER, "DotIdle", 1.0, 0.0, 0.0, 0.0, 0.0, False),
        ("Flow B · 2. Opening Spring", "2. Opening Cross-Morph (302×174 · r=18 · Pill Fades + Cards Bloom)", "Pill Bar fades 1→0 (p: 0→0.35, op=0.28) while Top Bar & cards cascade in", 540, 302, 174, 18, 79, SHELL_HOVER_BORDER, "Playing", 0.28, 0.28, 0.75, 0.48, 0.22, False),
        ("Flow B · 3. Expanded Hover", "3. Expanded Hover (408×382 · r=20 · Click Top Bar Pin or Super+N → Pin)", "Pill Bar hidden (op=0.0) · Top Bar (y=5..37, Pin=False) + Bento (y=37..373)", 1040, 408, 382, 20, 26, SHELL_HOVER_BORDER, "Playing", 0.0, 0.0, 1.0, 1.0, 1.0, False),
        ("Flow B · 4. Pinned State", "4. Pinned State (408×382 · Quiet 1px Amber Border + Active Pin Icon)", ".notch-shell-pinned (#F59E0B6B) + .pin-btn-active (no PINNED strip or text badge)", 1540, 408, 382, 20, 26, SHELL_PINNED_BORDER, "Playing", 0.0, 0.0, 1.0, 1.0, 1.0, True),
        ("Flow B · 5. Collapsing Spring", "5. Collapsing Cross-Morph (292×154 · Body Exits · Pill Reforms)", "Top Bar & cards exit first · Pill Bar cross-morphs 0→1 as p: 0.35→0 · popdown_all()", 2040, 292, 154, 18, 84, SHELL_BORDER, "Playing", 0.36, 0.36, 0.35, 0.15, 0.0, False),
    ]
    b_screens: dict[str, int] = {}
    b_pills: dict[str, int] = {}
    b_shells: dict[str, int] = {}

    for frame_name, caption, spec_note, sx, sw, sh, sr, shell_x, shell_stroke, sm_state, pill_op, badge_op, media_op, timer_op, clip_op, focus_ring in flow_b_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)
        shell = fc.node(
            "frame",
            parent=screen,
            name="Notch Shell",
            x=shell_x,
            y=12,
            width=sw,
            height=sh,
            props={"fill": SHELL_BG, "stroke": shell_stroke, "strokeWeight": 1, "cornerRadius": sr, "clip": True},
        )
        is_collapsed = frame_name == "Flow B · 1. Collapsed Idle"
        body = fc.node("frame", parent=shell, name="Expanded Body", x=0, y=0, width=408, height=382, props={"fill": "#00000000", "opacity": 0.0 if is_collapsed else 1.0})
        fc.instantiate(fnd.top_bar, body, 11, 5, name="Top Bar", variant={"Pinned": "True" if frame_name == "Flow B · 4. Pinned State" else "False"}, props={"opacity": media_op})
        place_media_card(fc, fnd, body, 11, 37, card_opacity=media_op)
        place_pomodoro_card(fc, fnd, body, 215, 37, card_opacity=timer_op, primary_focus_ring=focus_ring)
        place_clipboard_card(fc, fnd, body, 11, 221, layout="Default", card_opacity=clip_op, row_overrides={"Clip Row · A": ("Pinned", 1.0)})

        pill = place_pill(
            fc,
            fnd,
            shell,
            0,
            0,
            sw,
            seamless=True,
            status_state=sm_state,
            title_text="Notch" if sm_state == "DotIdle" else "♪ Midnight City",
            timer_badge=("14:32", "#F59E0B2E", "#F59E0B66"),
            badge_opacity=badge_op,
            pill_opacity=pill_op,
        )

        b_screens[frame_name] = screen
        b_pills[frame_name] = pill
        b_shells[frame_name] = shell

    fc.flow_add(b_screens["Flow B · 1. Collapsed Idle"], "Flow B · Shell Expand, Pin & Collapse")
    fc.interact(b_shells["Flow B · 1. Collapsed Idle"], {"type": "mouseEnter"}, b_screens["Flow B · 2. Opening Spring"], 160, SPRING_360)
    fc.interact(b_pills["Flow B · 1. Collapsed Idle"], {"type": "onClick"}, b_screens["Flow B · 4. Pinned State"], 360, SPRING_360)
    fc.interact(b_screens["Flow B · 1. Collapsed Idle"], {"type": "keyPress", "key": "n"}, b_screens["Flow B · 4. Pinned State"], 360, SPRING_360)
    fc.interact(b_screens["Flow B · 2. Opening Spring"], {"type": "afterDelay", "ms": 180}, b_screens["Flow B · 3. Expanded Hover"], 200, SPRING_360)
    fc.interact(b_shells["Flow B · 2. Opening Spring"], {"type": "onClick"}, b_screens["Flow B · 4. Pinned State"], 200, SPRING_360)
    fc.interact(b_shells["Flow B · 3. Expanded Hover"], {"type": "onClick"}, b_screens["Flow B · 4. Pinned State"], 180, "easeOut")
    fc.interact(b_screens["Flow B · 3. Expanded Hover"], {"type": "keyPress", "key": "n"}, b_screens["Flow B · 4. Pinned State"], 180, "easeOut")
    fc.interact(b_shells["Flow B · 3. Expanded Hover"], {"type": "mouseLeave"}, b_screens["Flow B · 5. Collapsing Spring"], 160, SPRING_360)
    fc.interact(b_screens["Flow B · 3. Expanded Hover"], {"type": "keyPress", "key": "Escape"}, b_screens["Flow B · 5. Collapsing Spring"], 160, SPRING_360)
    fc.interact(b_shells["Flow B · 4. Pinned State"], {"type": "onClick"}, b_screens["Flow B · 5. Collapsing Spring"], 160, SPRING_360)
    fc.interact(b_screens["Flow B · 4. Pinned State"], {"type": "keyPress", "key": "n"}, b_screens["Flow B · 5. Collapsing Spring"], 160, SPRING_360)
    fc.interact(b_screens["Flow B · 4. Pinned State"], {"type": "keyPress", "key": "Escape"}, b_screens["Flow B · 5. Collapsing Spring"], 160, SPRING_360)
    fc.interact(b_screens["Flow B · 5. Collapsing Spring"], {"type": "afterDelay", "ms": 180}, b_screens["Flow B · 1. Collapsed Idle"], 180, SPRING_360)

    # ------------------------------------------------------------------
    # Flow C · Pomodoro Lifecycle & Auto-Transition
    # ------------------------------------------------------------------
    row_y = 1796
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow C Header",
        x=40,
        y=row_y,
        width=2200,
        height=18,
        text="Flow C · Pomodoro Lifecycle & Auto-Transition: Idle (25:00) → Running Focus (14:32) ↔ Paused (14:32 ⏸) → Ending (00:01) → Morph (120ms) → Break (05:00)",
        props={"fill": DOT_BREAK, "fontSize": 13, "fontWeight": 700},
    )

    flow_c_specs = [
        ("Flow C · 1. Idle", "1. Idle (25:00 · Flow Start · Click Start or Bar)", "Status Morph=DotIdle · 0 dots · Preset from state.conf (25m Focus / 5m Break default, 1..=180) · Click Start/Bar → Running", 40, dict(sm_state="DotIdle", sm_color=None, badge_op=0.0, badge_text="25:00", badge_bg="#F59E0B2E", badge_border="#F59E0B66", badge_tc=BTN_PRIMARY_TEXT, dots=["#FFFFFF29"] * 4, focus_v="Primary", focus_ov=None, break_v="Ghost", break_ov=None, bar_c=DOT_RUNNING, prog=1.0, readout="25:00", sub="FOCUS", primary_label="Start", primary_v="Primary", primary_ov=None)),
        ("Flow C · 2. Running Focus", "2. Running Focus (14:32 · Click Pause → 3 · Click Bar → 4)", "Status Morph=DotFocus (#F59E0B) · bar damp 14s⁻¹ · pill badge 14:32 amber (220ms)", 540, dict(sm_state="DotFocus", sm_color=None, badge_op=1.0, badge_text="14:32", badge_bg="#F59E0B2E", badge_border="#F59E0B66", badge_tc=BTN_PRIMARY_TEXT, dots=[DOT_RUNNING, DOT_RUNNING, "#FFFFFF29", "#FFFFFF29"], focus_v="Primary", focus_ov=None, break_v="Ghost", break_ov=None, bar_c=DOT_RUNNING, prog=0.58, readout="14:32", sub="FOCUS", primary_label="Pause", primary_v="Primary", primary_ov=None)),
        ("Flow C · 3. Paused", "3. Paused (14:32 ⏸ · Click Resume → 2 · Click Bar → 4)", "Status Morph=DotPaused (#60A5FA) · badge 14:32 ⏸ (220ms CSS) · sub=PAUSED", 1040, dict(sm_state="DotPaused", sm_color=None, badge_op=1.0, badge_text="14:32 ⏸", badge_bg="#60A5FA29", badge_border="#60A5FA61", badge_tc=DOT_PAUSED, dots=[DOT_RUNNING, DOT_RUNNING, "#FFFFFF29", "#FFFFFF29"], focus_v="Primary", focus_ov=None, break_v="Ghost", break_ov=None, bar_c=DOT_RUNNING, prog=0.58, readout="14:32", sub="PAUSED", primary_label="Resume", primary_v="Primary", primary_ov=None)),
        ("Flow C · 4. Focus Ending", "4. Focus Ending (00:01 · Auto 900ms or Click Bar → Morph)", "1s remaining · auto_transition=true · triggers start_next_phase() on 1→0 tick", 1540, dict(sm_state="DotFocus", sm_color=None, badge_op=1.0, badge_text="00:01", badge_bg="#F59E0B2E", badge_border="#F59E0B66", badge_tc=BTN_PRIMARY_TEXT, dots=[DOT_RUNNING, DOT_RUNNING, "#FFFFFF29", "#FFFFFF29"], focus_v="Primary", focus_ov=None, break_v="Ghost", break_ov=None, bar_c=DOT_RUNNING, prog=0.01, readout="00:01", sub="FOCUS", primary_label="Pause", primary_v="Primary", primary_ov=None)),
        ("Flow C · 5. Auto-Transition Morph", "5. Color & Bar Morph (t = 120ms · afterDelay 120ms → Break)", "progress damp 14s⁻¹ (refill 0→1) · RGB damp 12s⁻¹ (#F59E0B→#2DD4BF) · dot 3 fades in", 2040, dict(sm_state="DotBreak", sm_color="#7FBCA8", badge_op=1.0, badge_text="05:00", badge_bg="#7FBCA830", badge_border="#7FBCA86C", badge_tc="#99E2D0", dots=[DOT_RUNNING, DOT_RUNNING, "#F59E0B99", "#FFFFFF29"], focus_v="Ghost", focus_ov=None, break_v=None, break_ov=("#2DD4BF1A", "#2DD4BF3D", "#99E2D0"), bar_c="#7FBCA8", prog=0.50, readout="05:00", sub="BREAK", primary_label="Pause", primary_v=None, primary_ov=("#7FBCA838", "#7FBCA873", "#99E2D0"))),
        ("Flow C · 6. Break Settled", "6. Break Settled (05:00 · Click Reset → Idle · Click Focus → 2)", "Status Morph=DotBreak (#2DD4BF) · teal bar/badge · 3rd session dot filled (240ms)", 2540, dict(sm_state="DotBreak", sm_color=None, badge_op=1.0, badge_text="05:00", badge_bg=BTN_BREAK_BG, badge_border=BTN_BREAK_BORDER, badge_tc=BTN_BREAK_TEXT, dots=[DOT_RUNNING, DOT_RUNNING, DOT_RUNNING, "#FFFFFF29"], focus_v="Ghost", focus_ov=None, break_v="Break", break_ov=None, bar_c=DOT_BREAK, prog=1.0, readout="05:00", sub="BREAK", primary_label="Pause", primary_v="Break", primary_ov=None)),
    ]
    c_screens: dict[str, int] = {}
    c_widgets: dict[str, dict[str, int]] = {}

    for frame_name, caption, spec_note, sx, cfg in flow_c_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)
        shell = fc.node("frame", parent=screen, name="Notch Shell", x=26, y=12, width=408, height=382, props={"fill": SHELL_BG, "stroke": SHELL_PINNED_BORDER, "strokeWeight": 1, "cornerRadius": 20, "clip": True})
        fc.instantiate(fnd.top_bar, shell, 11, 5, name="Top Bar", variant={"Pinned": "True"})
        place_media_card(fc, fnd, shell, 11, 37, has_media=(frame_name != "Flow C · 1. Idle"), status_state="DotIdle" if frame_name == "Flow C · 1. Idle" else "Playing")
        p_refs = place_pomodoro_card(
            fc,
            fnd,
            shell,
            215,
            37,
            completed_dots=cfg["dots"],
            focus_variant=cfg["focus_v"],
            focus_override=cfg["focus_ov"],
            break_variant=cfg["break_v"],
            break_override=cfg["break_ov"],
            auto_on=True,
            bar_color=cfg["bar_c"],
            bar_progress=cfg["prog"],
            readout=cfg["readout"],
            sub_text=cfg["sub"],
            primary_label=cfg["primary_label"],
            primary_variant=cfg["primary_v"],
            primary_override=cfg["primary_ov"],
        )
        place_clipboard_card(fc, fnd, shell, 11, 221, layout="Default", row_overrides={"Clip Row · A": ("Pinned", 1.0)})
        place_pill(
            fc,
            fnd,
            shell,
            0,
            0,
            408,
            seamless=True,
            status_state=cfg["sm_state"],
            status_color=cfg["sm_color"],
            title_text="Notch" if frame_name == "Flow C · 1. Idle" else "♪ Midnight City",
            timer_badge=(cfg["badge_text"], cfg["badge_bg"], cfg["badge_border"]),
            badge_text_color=cfg["badge_tc"],
            badge_opacity=cfg["badge_op"],
            pill_opacity=0.0,
        )

        c_screens[frame_name] = screen
        c_widgets[frame_name] = p_refs

    fc.flow_add(c_screens["Flow C · 1. Idle"], "Flow C · Pomodoro Lifecycle & Auto-Transition")
    fc.interact(c_widgets["Flow C · 1. Idle"]["btn_primary"], {"type": "onClick"}, c_screens["Flow C · 2. Running Focus"], 220, "easeOut")
    fc.interact(c_widgets["Flow C · 1. Idle"]["bar_hit"], {"type": "onClick"}, c_screens["Flow C · 2. Running Focus"], 220, "easeOut")
    fc.interact(c_widgets["Flow C · 2. Running Focus"]["btn_primary"], {"type": "onClick"}, c_screens["Flow C · 3. Paused"], 220, "easeOut")
    fc.interact(c_widgets["Flow C · 2. Running Focus"]["bar_hit"], {"type": "onClick"}, c_screens["Flow C · 4. Focus Ending"], 200, "easeOut")
    fc.interact(c_widgets["Flow C · 3. Paused"]["btn_primary"], {"type": "onClick"}, c_screens["Flow C · 2. Running Focus"], 220, "easeOut")
    fc.interact(c_widgets["Flow C · 3. Paused"]["bar_hit"], {"type": "onClick"}, c_screens["Flow C · 4. Focus Ending"], 200, "easeOut")
    fc.interact(c_screens["Flow C · 4. Focus Ending"], {"type": "afterDelay", "ms": 900}, c_screens["Flow C · 5. Auto-Transition Morph"], 120, "easeOut")
    fc.interact(c_widgets["Flow C · 4. Focus Ending"]["bar_hit"], {"type": "onClick"}, c_screens["Flow C · 5. Auto-Transition Morph"], 120, "easeOut")
    fc.interact(c_screens["Flow C · 5. Auto-Transition Morph"], {"type": "afterDelay", "ms": 120}, c_screens["Flow C · 6. Break Settled"], 240, "easeOut")
    fc.interact(c_widgets["Flow C · 6. Break Settled"]["btn_reset"], {"type": "onClick"}, c_screens["Flow C · 1. Idle"], 300, "easeOut")
    fc.interact(c_widgets["Flow C · 6. Break Settled"]["btn_focus"], {"type": "onClick"}, c_screens["Flow C · 2. Running Focus"], 300, "easeOut")

    # ------------------------------------------------------------------
    # Flow D · Collapsed Pill Width & Ambient Morphs
    # ------------------------------------------------------------------
    row_y = 2366
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow D Header",
        x=40,
        y=row_y,
        width=2000,
        height=18,
        text="Flow D · Collapsed Pill Width & Single-Object Morphs: Idle (224×34 DotIdle) → Media Playing (224×34) → Media + Timer (288×34) → Paused Dot (288×34) → Idle",
        props={"fill": DOT_MINT, "fontSize": 13, "fontWeight": 700},
    )

    flow_d_specs = [
        ("Flow D · 1. Idle", "1. Idle (224×34 · DotIdle · Click Pill)", "COLLAPSED_WIDTH 224×34 · Status Morph=DotIdle (#64748B) · click → bloom to 3 bars", 40, 224, "DotIdle", "Notch", None, 0.0),
        ("Flow D · 2. Media Playing", "2. Media Playing (224×34 · Dot Blooms → 3 Bars)", "1 object reforms: DotIdle→Playing (3 #34D399 bars) · +Timer → width damps 224→288 (16s⁻¹)", 540, 224, "Playing", "♪ Midnight City", None, 0.0),
        ("Flow D · 3. Media + Timer", "3. Media + Timer Running (288×34 · Width Damp)", "COLLAPSED_DUAL_WIDTH 288×34 · anim_collapsed_width damp 16s⁻¹ (~187ms) · badge 14:32", 1040, 288, "Playing", "♪ Midnight City", ("14:32", "#F59E0B2E", "#F59E0B66"), 1.0),
        ("Flow D · 4. Paused + Timer", "4. Media Paused + Timer (288×34 · 3 Bars → 1 Blue Dot)", "Status Morph Playing→Converging→DotPaused (#60A5FA) · badge 14:32 ⏸ (CSS 220ms)", 1540, 288, "DotPaused", "♪ Midnight City", ("14:32 ⏸", "#60A5FA29", "#60A5FA61"), 1.0),
        ("Flow D · 5. Back to Idle", "5. Settled to Idle (224×34 · Click Pill → Replay)", "width damp 288→224 (16s⁻¹) · badge exits · Status Morph DotPaused→DotIdle (#64748B)", 2040, 224, "DotIdle", "Notch", ("14:32 ⏸", "#60A5FA29", "#60A5FA61"), 0.0),
    ]
    d_screens: dict[str, int] = {}
    d_pills: dict[str, int] = {}

    for frame_name, caption, spec_note, sx, pw, sm_state, title_t, badge, b_op in flow_d_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)
        shell_x = (460 - pw) / 2
        shell = fc.node("frame", parent=screen, name="Notch Shell", x=shell_x, y=12, width=pw, height=34, props={"fill": SHELL_BG, "stroke": SHELL_BORDER, "strokeWeight": 1, "cornerRadius": 17, "clip": True})
        pill = place_pill(
            fc,
            fnd,
            shell,
            0,
            0,
            pw,
            seamless=True,
            status_state=sm_state,
            title_text=title_t,
            timer_badge=badge,
            badge_text_color=DOT_PAUSED if badge and "⏸" in badge[0] else BTN_PRIMARY_TEXT,
            badge_opacity=b_op,
        )
        fc.node("text", parent=screen, name="Viewport Context", x=40, y=210, width=380, height=20, text=f"Collapsed Top-Center Pill · {pw}×34px · Status={sm_state}", props={"fill": TEXT_DIM, "fontSize": 11, "textAlign": "center"})
        d_screens[frame_name] = screen
        d_pills[frame_name] = pill

    fc.flow_add(d_screens["Flow D · 1. Idle"], "Flow D · Collapsed Pill Width Morphs")
    fc.interact(d_pills["Flow D · 1. Idle"], {"type": "onClick"}, d_screens["Flow D · 2. Media Playing"], 200, SPRING_360)
    fc.interact(d_pills["Flow D · 2. Media Playing"], {"type": "onClick"}, d_screens["Flow D · 3. Media + Timer"], 190, "easeOut")
    fc.interact(d_pills["Flow D · 3. Media + Timer"], {"type": "onClick"}, d_screens["Flow D · 4. Paused + Timer"], 220, "easeOut")
    fc.interact(d_pills["Flow D · 4. Paused + Timer"], {"type": "onClick"}, d_screens["Flow D · 5. Back to Idle"], 190, "easeOut")
    fc.interact(d_pills["Flow D · 5. Back to Idle"], {"type": "onClick"}, d_screens["Flow D · 1. Idle"], 190, "easeOut")

    # ------------------------------------------------------------------
    # Flow E · Transient System HUD (Volume, Brightness, Caps Lock & Mic Mute)
    # ------------------------------------------------------------------
    row_y = 2936
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow E Header",
        x=40,
        y=row_y,
        width=4200,
        height=18,
        text="Flow E · Transient System HUD (Volume, Brightness, Caps Lock & Mic Mute): Ambient → Volume 72% → Muted 0% → Brightness 80% → Caps ON → Caps OFF → Mic Muted → Mic Live → Auto-Dismiss (1500ms)",
        props={"fill": HUD_BRIGHT_COLOR, "fontSize": 13, "fontWeight": 700},
    )

    flow_e_specs = [
        ("Flow E · 1. Ambient Pill", "1. Ambient Pill (288×34 · Click or Press V → Volume HUD)", "Ambient Status Morph + Title + Badge + Clock · pactl/wpctl sink/source, sysfs brightness, or XKB Caps Lock", 40, None, None, "Ambient Pill (288×34)"),
        ("Flow E · 2. Volume HUD", "2. Volume HUD (Vector Speaker 72% · Click or Press M → Muted)", "18×18 Cairo speaker + 3 wave arcs (#34D399) · hud_opacity 18s⁻¹ (167ms) · hud_bar 20s⁻¹ (150ms)", 540, ("Bar", 0.72, HUD_VOL_COLOR, "72%"), None, "Volume HUD · #34D399 · 72%"),
        ("Flow E · 3. Muted HUD", "3. Muted HUD (Vector Mute Slash · Click or Press B → Brightness)", "wpctl [MUTED] or 0% · speaker + slash (#9CA3AF) · bar 0% · hud_display_color 14s⁻¹", 1040, ("Muted", 0.0, HUD_MUTED_COLOR, "Muted"), None, "Volume Muted · #9CA3AF · 0%"),
        ("Flow E · 4. Brightness HUD", "4. Brightness HUD (Vector Sun 80% · Click or Press C → Caps ON)", "18×18 Cairo sun disc + 8 rays (#FABF24) · udevadm backlight · 1500ms dismiss timer reset", 1540, ("Bright", 0.80, HUD_BRIGHT_COLOR, "80%"), None, "Brightness HUD · #FABF24 · 80%"),
        ("Flow E · 5. Caps Lock ON", "5. Caps Lock ON (⇪ Switch Right · Click or Press C → Caps OFF)", "XKB StateNotify LOCK · keycap & thumb glide 0→1 (20s⁻¹) · sky blue #60A5FA · 1500ms timer", 2040, None, "CapsOn", "Caps Lock ON · #60A5FA · Thumb Right"),
        ("Flow E · 6. Caps Lock OFF", "6. Caps Lock OFF (⇪ Switch Left · Click or Press X → Mic Muted)", "Single switch thumb glides 1→0 (20s⁻¹) · RGB blends #60A5FA→#9CA3AF · timer reset", 2540, None, "CapsOff", "Caps Lock OFF · #9CA3AF · Thumb Left"),
        ("Flow E · 7. Mic Muted", "7. Mic Muted (Mic Slashed · Click or Press X → Mic Live)", "pactl on source · @DEFAULT_AUDIO_SOURCE@ [MUTED] · thumb Left · danger #EF4444/#FCA5A5", 3040, None, "MicMuted", "Mic Muted · #EF4444 · Thumb Left"),
        ("Flow E · 8. Mic Live", "8. Mic Live (Mic Unmuted · Auto 1500ms → Dismiss)", "Single switch morphs Left→Right (20s⁻¹) · RGB #EF4444→#34D399 · badge MUTED→LIVE", 3540, None, "MicLive", "Mic Live · #34D399 · Thumb Right"),
        ("Flow E · 9. Auto-Dismiss", "9. Auto-Dismiss (288×34 · Click Pill → Replay Volume)", "t=1500ms timeout · hud_opacity→0 (18s⁻¹) · ambient pill cross-fades back", 4040, None, None, "Auto-Dismissed → Ambient Pill"),
    ]
    e_screens: dict[str, int] = {}
    e_pills: dict[str, int] = {}

    for frame_name, caption, spec_note, sx, hud_cfg, toggle_cfg, ctx_label in flow_e_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)
        shell = fc.node("frame", parent=screen, name="Notch Shell", x=(460 - 288) / 2, y=12, width=288, height=34, props={"fill": SHELL_BG, "stroke": SHELL_BORDER, "strokeWeight": 1, "cornerRadius": 17, "clip": True})
        pill = place_pill(
            fc,
            fnd,
            shell,
            0,
            0,
            288,
            seamless=True,
            status_state="Playing",
            title_text="♪ Midnight City",
            timer_badge=("14:32", "#F59E0B2E", "#F59E0B66"),
            badge_opacity=1.0,
            hud=hud_cfg,
            toggle_mode=toggle_cfg,
        )
        fc.node("text", parent=screen, name="Viewport Context", x=40, y=210, width=380, height=20, text=ctx_label, props={"fill": TEXT_DIM, "fontSize": 11, "textAlign": "center"})
        e_screens[frame_name] = screen
        e_pills[frame_name] = pill

    fc.flow_add(e_screens["Flow E · 1. Ambient Pill"], "Flow E · Transient System HUD")
    fc.interact(e_pills["Flow E · 1. Ambient Pill"], {"type": "onClick"}, e_screens["Flow E · 2. Volume HUD"], 167, "easeOut")
    fc.interact(e_screens["Flow E · 1. Ambient Pill"], {"type": "keyPress", "key": "v"}, e_screens["Flow E · 2. Volume HUD"], 167, "easeOut")
    fc.interact(e_screens["Flow E · 2. Volume HUD"], {"type": "onClick"}, e_screens["Flow E · 3. Muted HUD"], 150, "easeOut")
    fc.interact(e_screens["Flow E · 2. Volume HUD"], {"type": "keyPress", "key": "m"}, e_screens["Flow E · 3. Muted HUD"], 150, "easeOut")
    fc.interact(e_screens["Flow E · 3. Muted HUD"], {"type": "onClick"}, e_screens["Flow E · 4. Brightness HUD"], 150, "easeOut")
    fc.interact(e_screens["Flow E · 3. Muted HUD"], {"type": "keyPress", "key": "b"}, e_screens["Flow E · 4. Brightness HUD"], 150, "easeOut")
    fc.interact(e_pills["Flow E · 4. Brightness HUD"], {"type": "onClick"}, e_screens["Flow E · 5. Caps Lock ON"], 167, "easeOut")
    fc.interact(e_screens["Flow E · 4. Brightness HUD"], {"type": "keyPress", "key": "c"}, e_screens["Flow E · 5. Caps Lock ON"], 167, "easeOut")
    fc.interact(e_pills["Flow E · 5. Caps Lock ON"], {"type": "onClick"}, e_screens["Flow E · 6. Caps Lock OFF"], 167, "easeOut")
    fc.interact(e_pills["Flow E · 5. Caps Lock ON"], {"type": "keyPress", "key": "c"}, e_screens["Flow E · 6. Caps Lock OFF"], 167, "easeOut")
    fc.interact(e_pills["Flow E · 6. Caps Lock OFF"], {"type": "onClick"}, e_screens["Flow E · 7. Mic Muted"], 167, "easeOut")
    fc.interact(e_screens["Flow E · 6. Caps Lock OFF"], {"type": "keyPress", "key": "x"}, e_screens["Flow E · 7. Mic Muted"], 167, "easeOut")
    fc.interact(e_pills["Flow E · 7. Mic Muted"], {"type": "onClick"}, e_screens["Flow E · 8. Mic Live"], 167, "easeOut")
    fc.interact(e_screens["Flow E · 7. Mic Muted"], {"type": "keyPress", "key": "x"}, e_screens["Flow E · 8. Mic Live"], 167, "easeOut")
    fc.interact(e_screens["Flow E · 8. Mic Live"], {"type": "afterDelay", "ms": 1500}, e_screens["Flow E · 9. Auto-Dismiss"], 167, "easeOut")
    fc.interact(e_pills["Flow E · 8. Mic Live"], {"type": "onClick"}, e_screens["Flow E · 9. Auto-Dismiss"], 167, "easeOut")
    fc.interact(e_pills["Flow E · 9. Auto-Dismiss"], {"type": "onClick"}, e_screens["Flow E · 2. Volume HUD"], 167, "easeOut")

    # ------------------------------------------------------------------
    # Flow F · Clipboard Micro-Interactions (Identity-Based Row Glide + Clear↔Undo)
    # ------------------------------------------------------------------
    row_y = 3506
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow F Header",
        x=40,
        y=row_y,
        width=2200,
        height=18,
        text="Flow F · Clipboard Continuity (Identity Rows): Default List → Row B Glides to Slot 1 (Pin) → Quick Copy Flash (Copied!) → Clear Unpinned (Undo) → Restored",
        props={"fill": BTN_PRIMARY_TEXT, "fontSize": 13, "fontWeight": 700},
    )

    flow_f_specs = [
        ("Flow F · 1. Default List", "1. Default List (Flow Start · Click 📌 on Clip Row · B)", "Clip Row · A (y=40), Clip Row · B (y=72), Clip Row · C (y=104) · persistent layer IDs", 40, "Default", None, False, "Default", "Clear"),
        ("Flow F · 2. Pin Item", "2. Row B Glides to Slot 1 (Click Row A or Press 2)", "smartAnimate glides Clip Row · B y:72→40 & slides Clip Row · A y:40→72 (200ms customSpring)", 540, "BPinned", None, False, "Default", "Clear"),
        ("Flow F · 3. Quick Copy Flash", "3. Quick Copy Flash (Copied! · Click Clear → Unpinned)", "Key 2 / row click · flash_copied() 1200ms + Clip Row · A State=Copied (#34D399)", 1040, "BPinned", {"Clip Row · A": ("Copied", 1.0)}, True, "Default", "Clear"),
        ("Flow F · 4. Clear Unpinned", "4. Clear Unpinned (Undo 4s · Click Undo → Restore)", "Clip Row · A & C fade out (op=0), Row B stays · Btn Clear reforms in place Clear→Undo", 1540, "BPinned", {"Clip Row · A": ("Default", 0.0), "Clip Row · C": ("Default", 0.0)}, False, "Undo", "Undo"),
        ("Flow F · 5. Undo Restored", "5. Undo Restored (Rows Glide Back · Click Pin B → Reset)", "restore_unpinned() fades Row A & C back in (op=1) · Btn Clear reforms Undo→Clear", 2040, "BPinned", None, False, "Default", "Clear"),
    ]
    f_screens: dict[str, int] = {}
    f_widgets: dict[str, dict] = {}

    for frame_name, caption, spec_note, sx, cb_layout, row_ov, toast_on, clr_style, clr_lbl in flow_f_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)
        shell = fc.node("frame", parent=screen, name="Notch Shell", x=26, y=12, width=408, height=382, props={"fill": SHELL_BG, "stroke": SHELL_PINNED_BORDER, "strokeWeight": 1, "cornerRadius": 20, "clip": True})
        fc.instantiate(fnd.top_bar, shell, 11, 5, name="Top Bar", variant={"Pinned": "True"})
        place_media_card(fc, fnd, shell, 11, 37)
        place_pomodoro_card(fc, fnd, shell, 215, 37)
        c_refs = place_clipboard_card(
            fc,
            fnd,
            shell,
            11,
            221,
            layout=cb_layout,
            show_toast=toast_on,
            row_overrides=row_ov,
            clear_btn_style=clr_style,
            clear_btn_label=clr_lbl,
        )
        place_pill(fc, fnd, shell, 0, 0, 408, seamless=True, status_state="Playing", title_text="♪ Midnight City", timer_badge=("14:32", "#F59E0B2E", "#F59E0B66"), badge_opacity=1.0, pill_opacity=0.0)
        f_screens[frame_name] = screen
        f_widgets[frame_name] = c_refs

    fc.flow_add(f_screens["Flow F · 1. Default List"], "Flow F · Clipboard Continuity")
    fc.interact(f_widgets["Flow F · 1. Default List"]["pin_toggles"]["Clip Row · B"], {"type": "onClick"}, f_screens["Flow F · 2. Pin Item"], 220, SPRING_360)
    fc.interact(f_widgets["Flow F · 2. Pin Item"]["rows"]["Clip Row · A"], {"type": "onClick"}, f_screens["Flow F · 3. Quick Copy Flash"], 150, "easeOut")
    fc.interact(f_screens["Flow F · 2. Pin Item"], {"type": "keyPress", "key": "2"}, f_screens["Flow F · 3. Quick Copy Flash"], 150, "easeOut")
    fc.interact(f_widgets["Flow F · 3. Quick Copy Flash"]["btn_clear"], {"type": "onClick"}, f_screens["Flow F · 4. Clear Unpinned"], 180, "easeOut")
    fc.interact(f_widgets["Flow F · 4. Clear Unpinned"]["btn_clear"], {"type": "onClick"}, f_screens["Flow F · 5. Undo Restored"], 180, "easeOut")
    fc.interact(f_widgets["Flow F · 5. Undo Restored"]["pin_toggles"]["Clip Row · B"], {"type": "onClick"}, f_screens["Flow F · 1. Default List"], 220, SPRING_360)

    # ------------------------------------------------------------------
    # Flow G · Fullscreen Auto-Hide & Re-Appear (Planned Motion Spec)
    # ------------------------------------------------------------------
    row_y = 4076
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow G Header",
        x=40,
        y=row_y,
        width=2000,
        height=18,
        text="Flow G · Fullscreen Auto-Hide & Re-Appear (Planned Slide Spec): Visible (y=6) → Sliding Out (y=-14) → Hidden (y=-40) → Gliding Back In (y=6)",
        props={"fill": DOT_PAUSED, "fontSize": 13, "fontWeight": 700},
    )

    flow_g_specs = [
        ("Flow G · 1. Visible Pill", "1. Visible (y = 6 · Flow Start · Click or Press F → Fullscreen)", "y=6, opacity=1.0 · FullscreenMonitor 500ms poll checks _NET_WM_STATE_FULLSCREEN", 40, 6, 1.0, 0.0),
        ("Flow G · 2. Sliding Out", "2. Sliding Out (y = -14 · t = 110ms · afterDelay 110ms → Hidden)", "Planned slide+fade out (220ms easeOut) · y=6→-14, opacity=1.0→0.40 · clips at top edge", 540, -14, 0.40, 0.25),
        ("Flow G · 3. Hidden", "3. Hidden (y = -40 · Click Screen or Press F → Exit Fullscreen)", "y=-40, opacity=0.0 · input region cleared · currently snaps via window.set_visible(false)", 1040, -40, 0.0, 0.55),
        ("Flow G · 4. Gliding Back In", "4. Gliding Back In (y = 6 · Click Pill → Loop)", "Planned slide+fade in (220ms easeOut) · y=-40→6, opacity=0→1.0 · X11 top-center restored", 1540, 6, 1.0, 0.0),
    ]
    g_screens: dict[str, int] = {}
    g_pills: dict[str, int] = {}

    for frame_name, caption, spec_note, sx, py, pop, fs_op in flow_g_specs:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, screen_y)
        screen = create_proto_screen(fc, frame_name, sx, screen_y)
        pill = place_pill(
            fc,
            fnd,
            screen,
            (460 - 224) / 2,
            py,
            224,
            seamless=False,
            status_state="Playing",
            title_text="♪ Midnight City",
            pill_opacity=pop,
        )
        fc.node("text", parent=screen, name="Fullscreen Label", x=40, y=210, width=380, height=20, text="Fullscreen App Active (Notch Hidden · Click or Press F)", props={"fill": TEXT_MUTED, "fontSize": 11, "textAlign": "center", "opacity": fs_op})
        g_screens[frame_name] = screen
        g_pills[frame_name] = pill

    fc.flow_add(g_screens["Flow G · 1. Visible Pill"], "Flow G · Fullscreen Auto-Hide & Re-Appear")
    fc.interact(g_pills["Flow G · 1. Visible Pill"], {"type": "onClick"}, g_screens["Flow G · 2. Sliding Out"], 110, "easeOut")
    fc.interact(g_pills["Flow G · 1. Visible Pill"], {"type": "keyPress", "key": "f"}, g_screens["Flow G · 2. Sliding Out"], 110, "easeOut")
    fc.interact(g_screens["Flow G · 2. Sliding Out"], {"type": "afterDelay", "ms": 110}, g_screens["Flow G · 3. Hidden"], 110, "easeOut")
    fc.interact(g_screens["Flow G · 3. Hidden"], {"type": "onClick"}, g_screens["Flow G · 4. Gliding Back In"], 220, "easeOut")
    fc.interact(g_screens["Flow G · 3. Hidden"], {"type": "keyPress", "key": "f"}, g_screens["Flow G · 4. Gliding Back In"], 220, "easeOut")
    fc.interact(g_pills["Flow G · 4. Gliding Back In"], {"type": "onClick"}, g_screens["Flow G · 1. Visible Pill"], 150, "easeOut")


def _place_system_pill(
    fc: FigCraft,
    fnd: Foundation,
    parent: int,
    x: float,
    y: float,
    width: float,
    title: str,
    *,
    battery_state: str = "Discharging",
    wifi_state: str = "3",
    clock_mode: bool = False,
    timer_badge: str | None = None,
    status_state: str = "DotIdle",
    name: str = "System Pill",
    opacity: float = 1.0,
) -> int:
    pill_props: dict = {"fill": SHELL_BG, "stroke": SHELL_BORDER, "strokeWeight": 1, "cornerRadius": 17, "clip": True}
    if opacity != 1.0:
        pill_props["opacity"] = opacity
    pill = fc.node(
        "frame",
        parent=parent,
        name=name,
        x=x,
        y=y,
        width=width,
        height=34,
        props=pill_props,
    )
    fc.instantiate(fnd.status_morph, pill, 14, 9, name="Status Morph", variant={"State": status_state})
    title_w = 130 if width <= 224 else 132
    fc.node(
        "text",
        parent=pill,
        name="Title",
        x=38,
        y=9,
        width=title_w,
        height=16,
        text=title,
        props={"fill": TEXT_PRIMARY, "fontSize": 12, "fontWeight": 600},
    )
    cx = width - 14 - 34
    if timer_badge is not None:
        badge = fc.instantiate(fnd.pill_timer_badge, pill, cx - 62, 7, name="Timer Badge")
        badge_ch = fc.children_by_name(badge)
        fc.set_props(badge_ch["Pill Timer Text"]["id"], {"characters": timer_badge})
    if clock_mode:
        fc.node(
            "text",
            parent=pill,
            name="Pill Clock",
            x=cx,
            y=9,
            width=34,
            height=16,
            text="14:32",
            props={"fill": TEXT_MUTED, "fontSize": 11, "fontWeight": 600, "textAlign": "right"},
        )
    else:
        bat_abnormal = battery_state in ("Charging", "20%", "10%", "Critical")
        wifi_abnormal = wifi_state in ("Off", "Disconnected", "Limited-NoInternet", "Connecting")
        if bat_abnormal and wifi_abnormal:
            fc.instantiate(fnd.battery_glyph, pill, cx, 11, name="Battery", variant={"State": battery_state})
            fc.instantiate(fnd.wifi_glyph, pill, cx + 20, 9, name="Wi-Fi", variant={"State": wifi_state})
        elif bat_abnormal:
            fc.instantiate(fnd.battery_glyph, pill, cx + 8, 11, name="Battery", variant={"State": battery_state})
        elif wifi_abnormal:
            fc.instantiate(fnd.wifi_glyph, pill, cx + 9, 9, name="Wi-Fi", variant={"State": wifi_state})
        else:
            fc.instantiate(fnd.battery_glyph, pill, cx, 11, name="Battery", variant={"State": battery_state})
            fc.instantiate(fnd.wifi_glyph, pill, cx + 20, 9, name="Wi-Fi", variant={"State": wifi_state})
    return pill


def build_page4_flow_i(fc: FigCraft, fnd: Foundation) -> None:
    """Flow I · System Mirror (battery, Wi-Fi, tray, popovers, expand/fullscreen)."""
    row_y = 4646
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow I Header",
        x=40,
        y=row_y,
        width=2200,
        height=18,
        text="Flow I · System Mirror (battery / Wi-Fi / tray): Clock→Cluster → Charging → Thresholds → Wi-Fi States → HUD → Tray Populate/Overflow → Activate → Popovers → Expand/Fullscreen",
        props={"fill": DOT_RUNNING, "fontSize": 13, "fontWeight": 700},
    )

    frames: dict[str, int] = {}

    def screen_for(frame_name: str, caption: str, spec_note: str, sx: float, sy: float) -> int:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, sy)
        screen = create_proto_screen(fc, frame_name, sx, sy)
        frames[frame_name] = screen
        return screen

    # 1. Clock → abnormal cluster handoff (v0.4 quiet-cluster rule)
    s = screen_for("Flow I · 1. Clock→Cluster", "1. Quiet Clock (Normal) → Abnormal Cluster (224×34)", "Normal = clock in 34×16 slot · abnormal = ≤20% / charging / Wi-Fi off|limited · 1 icon centered", 40, screen_y)
    _place_system_pill(fc, fnd, s, 118, 40, 224, "Bohemian Rhapsody", clock_mode=True, status_state="Playing")
    _place_system_pill(fc, fnd, s, 118, 110, 224, "Bohemian Rhapsody", battery_state="20%", wifi_state="3", status_state="Playing")
    fc.node("text", parent=s, name="Clock Label", x=118, y=58, width=224, height=14, text="Normal: Clock (14:32)", props={"fill": TEXT_DIM, "fontSize": 10, "textAlign": "center"})
    fc.node("text", parent=s, name="Cluster Label", x=118, y=128, width=224, height=14, text="Abnormal: 1 icon centered (≤20%)", props={"fill": TEXT_DIM, "fontSize": 10, "textAlign": "center"})

    # 2. Battery charging
    s = screen_for("Flow I · 2. Battery Charging", "2. Battery Charging (Fill + ⚡ · 18s⁻¹)", "Neutral / charging blue · low/critical color wins · bolt stays while charging", 540, screen_y)
    _place_system_pill(fc, fnd, s, 118, 40, 224, "Bohemian Rhapsody", battery_state="Charging", status_state="Playing")
    fc.instantiate(fnd.battery_glyph, s, 80, 120, name="Battery Large", variant={"State": "Charging"})
    fc.instantiate(fnd.battery_glyph, s, 200, 120, name="Battery Low", variant={"State": "20%"})
    fc.node("text", parent=s, name="Charging Label", x=40, y=160, width=380, height=16, text="Connected: blue fill + amber bolt · 20% amber band", props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "center"})

    # 3. Battery thresholds
    s = screen_for("Flow I · 3. Battery Thresholds", "3. Battery Thresholds (20% / 10% / Critical)", "Amber clears >21 · red clears >11 · 2px stub at ≤1% · one HUD per discharge cycle", 1040, screen_y)
    for bx, state, label in ((60, "20%", "20% amber"), (180, "10%", "10% red"), (300, "Critical", "critical 2px")):
        fc.instantiate(fnd.battery_glyph, s, bx, 70, name=f"Battery {state}", variant={"State": state})
        fc.node("text", parent=s, name=f"Label {state}", x=bx - 20, y=100, width=80, height=14, text=label, props={"fill": TEXT_MUTED, "fontSize": 9, "textAlign": "center"})
    _place_system_pill(fc, fnd, s, 118, 150, 224, "Pomodoro", battery_state="10%", status_state="DotFocus")

    # 4. Wi-Fi strength
    s = screen_for("Flow I · 4. Wi-Fi Strength", "4. Wi-Fi Strength & Hysteresis (3/2/1)", "4-point band + 2 samples/3s · 49↔51 frozen · connected neutral", 1540, screen_y)
    for bx, state, label in ((55, "3", "3 bars ≥66"), (155, "2", "2 bars ≥33"), (255, "1", "1 bar")):
        fc.instantiate(fnd.wifi_glyph, s, bx, 70, name=f"Wi-Fi {state}", variant={"State": state})
        fc.node("text", parent=s, name=f"Label {state}", x=bx - 25, y=100, width=90, height=14, text=label, props={"fill": TEXT_MUTED, "fontSize": 9, "textAlign": "center"})
    _place_system_pill(fc, fnd, s, 118, 150, 224, "Bohemian Rhapsody", wifi_state="3", status_state="Playing")

    # 5. Wi-Fi states
    s = screen_for("Flow I · 5. Wi-Fi States", "5. Wi-Fi Off / Connecting / Disconnected / Limited", "Off = slash · Disconnected = dim arcs, never a slash · Limited = amber + dot", 40, screen_y + 500)
    for bx, state, label in ((45, "Connecting", "Connecting"), (145, "Disconnected", "On · no AP"), (245, "Limited-NoInternet", "Limited"), (345, "Off", "Off")):
        fc.instantiate(fnd.wifi_glyph, s, bx, 70, name=f"Wi-Fi {state}", variant={"State": state})
        fc.node("text", parent=s, name=f"Label {state}", x=bx - 20, y=100, width=80, height=14, text=label, props={"fill": TEXT_MUTED, "fontSize": 9, "textAlign": "center"})
    _place_system_pill(fc, fnd, s, 118, 150, 224, "Bohemian Rhapsody", wifi_state="Off", status_state="Playing")

    # 6. Transient HUD
    s = screen_for("Flow I · 6. Transient HUD", "6. Low Battery / Wi-Fi Transient (1500ms)", "Flow E reuse · 18/20/14 s⁻¹ · numeric % only here · fullscreen suppresses", 540, screen_y + 500)
    fc.instantiate(fnd.system_hud_status, s, 118, 50, name="Battery Low HUD", variant={"Mode": "BatteryLow"})
    fc.instantiate(fnd.system_hud_status, s, 118, 110, name="Wi-Fi HUD", variant={"Mode": "Wifi"})
    fc.node("text", parent=s, name="HUD Label", x=40, y=170, width=380, height=16, text="BatteryLow{pct} · Wifi{Off|Connecting|Limited}", props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "center"})

    # 7. Tray populate
    s = screen_for("Flow I · 7. Tray Populate", "7. Tray Populate / NewIcon (Top Bar · 28×28 targets)", "Watcher order · Notch filtered by PID/Id · 16px icons in 28px Top Bar targets", 1040, screen_y + 500)
    draw_bento_shell(fc, fnd, s, 26, 12, "Notch Shell", True)
    fc.node("text", parent=s, name="Tray Note", x=40, y=412, width=380, height=16, text="SNI snapshot → icons appear in Top Bar right slot", props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "center"})

    # 8. Add/remove/overflow
    s = screen_for("Flow I · 8. Tray Overflow", "8. Tray Add/Remove/Overflow (+N in Top Bar)", "3 icons, or 2 + +N in Top Bar · no width animation · right-click ContextMenu(x,y)", 1540, screen_y + 500)
    draw_bento_shell(fc, fnd, s, 26, 12, "Notch Shell", True)
    fc.node("text", parent=s, name="Overflow Note", x=40, y=406, width=380, height=16, text="4th item → 2 icons + +N · popover grid", props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "center"})

    # 9. Hover/press/activate
    s = screen_for("Flow I · 9. Tray Activate", "9. Tray Hover / Press / Activate / ContextMenu", "150ms hover · 90ms press · Activate(x,y) left-click · ContextMenu(x,y) right-click", 40, screen_y + 1000)
    for i, state in enumerate(("Default", "Hover", "Press", "Active")):
        fc.instantiate(fnd.tray_button, s, 70 + i * 80, 80, name=f"Tray {state}", variant={"State": state})
        fc.node("text", parent=s, name=f"Label {state}", x=60 + i * 80, y=114, width=60, height=14, text=state, props={"fill": TEXT_MUTED, "fontSize": 9, "textAlign": "center"})
    fc.node("text", parent=s, name="Activate Note", x=40, y=160, width=380, height=16, text="Left-click Activate(x,y) · Right-click ContextMenu(x,y) or fallback tooltip", props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "center"})

    # 10. Popovers & keyboard
    s = screen_for("Flow I · 10. Popovers", "10. Battery / Wi-Fi / Bluetooth Popovers (Top Bar)", "≤220px · below Top Bar · popdown_all on collapse/fullscreen · Esc closes first", 540, screen_y + 1000)
    draw_bento_shell(fc, fnd, s, 26, 12, "Notch Shell", True)
    fc.instantiate(fnd.system_popover, s, 148, 54, name="Battery Popover", variant={"Type": "Battery"})
    fc.node("text", parent=s, name="Popover Note", x=40, y=406, width=380, height=16, text="Battery · Wi-Fi · Bluetooth · +N grid (single level)", props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "center"})

    # 11. Expand/fullscreen coupling
    s = screen_for("Flow I · 11. Coupling", "11. Expand / Fullscreen Coupling", "Cluster fades with pill_bar (p 0→0.35) · Top Bar fades in · fullscreen wins", 1040, screen_y + 1000)
    draw_bento_shell(fc, fnd, s, 26, 12, "Notch Shell", True)
    fc.node("text", parent=s, name="Coupling Note", x=40, y=406, width=380, height=16, text="Collapsed cluster fades out · Top Bar fades in · popovers close", props={"fill": TEXT_MUTED, "fontSize": 10, "textAlign": "center"})

    fc.flow_add(frames["Flow I · 1. Clock→Cluster"], "Flow I · System Mirror")
    chain = [
        ("Flow I · 1. Clock→Cluster", "Flow I · 2. Battery Charging", 220),
        ("Flow I · 2. Battery Charging", "Flow I · 3. Battery Thresholds", 800),
        ("Flow I · 3. Battery Thresholds", "Flow I · 4. Wi-Fi Strength", 800),
        ("Flow I · 4. Wi-Fi Strength", "Flow I · 5. Wi-Fi States", 800),
        ("Flow I · 5. Wi-Fi States", "Flow I · 6. Transient HUD", 800),
        ("Flow I · 6. Transient HUD", "Flow I · 7. Tray Populate", 600),
        ("Flow I · 7. Tray Populate", "Flow I · 8. Tray Overflow", 600),
        ("Flow I · 8. Tray Overflow", "Flow I · 9. Tray Activate", 600),
        ("Flow I · 9. Tray Activate", "Flow I · 10. Popovers", 220),
        ("Flow I · 10. Popovers", "Flow I · 11. Coupling", 800),
        ("Flow I · 11. Coupling", "Flow I · 1. Clock→Cluster", 1500),
    ]
    for src, dest, ms in chain:
        fc.interact(frames[src], {"type": "onClick"}, frames[dest], ms, "easeOut")


def build_page4_flow_j(fc: FigCraft, fnd: Foundation) -> None:
    """Flow J · v0.4.1 Single Bento HUD, Pin Toggle, Bluetooth Popover & Collapse Reset (408×382)."""
    row_y = 6180
    screen_y = row_y + 46
    fc.node(
        "text",
        name="Flow J Header",
        x=40,
        y=row_y,
        width=2400,
        height=18,
        text="Flow J · v0.4.1 Single Bento HUD (408×382): Quiet Pill → TopBar Morph (p:0→0.35) → Hover → Top Bar Pin Toggle → Bluetooth Popover → Esc Popover-First Collapse",
        props={"fill": DOT_MINT, "fontSize": 13, "fontWeight": 700},
    )

    j_screens: dict[str, int] = {}

    def screen_for(frame_name: str, caption: str, spec_note: str, sx: float, sy: float) -> int:
        _add_flow_captions(fc, frame_name, caption, spec_note, sx, sy)
        screen = create_proto_screen(fc, frame_name, sx, sy)
        j_screens[frame_name] = screen
        return screen

    # 1. Collapsed Pill with Abnormal Battery (20%) + Wi-Fi (Off) — never Bluetooth
    s1 = screen_for(
        "Flow J · 1. Pill Abnormal",
        "1. Collapsed Pill (224×34 · Abnormal Battery/Wi-Fi Only)",
        "Quiet-cluster: clock default; abnormal ≤20% / charging / Wi-Fi off|limited; never Bluetooth",
        40,
        screen_y,
    )
    _place_system_pill(
        fc, fnd, s1, 118, 12, 224, "♪ Midnight City",
        battery_state="20%", wifi_state="Off", status_state="Playing", name="Pill Bar",
    )

    # 2. Pill → Top Bar Single-Object Morph (p=0.22, t≈80ms)
    s2 = screen_for(
        "Flow J · 2. Pill→TopBar Morph",
        "2. Pill→Top Bar Morph (p=0.22 · t≈80ms)",
        "pill_bar op=1→0 (p:0→0.35) · Top Bar op=0→1 same curve · glyphs hand off cleanly",
        540,
        screen_y,
    )
    shell2 = fc.node(
        "frame", parent=s2, name="Notch Shell", x=74, y=12, width=312, height=198,
        props={"fill": SHELL_BG, "stroke": SHELL_HOVER_BORDER, "strokeWeight": 1, "cornerRadius": 18.5, "clip": True},
    )
    body2 = fc.node("frame", parent=shell2, name="Expanded Body", x=0, y=0, width=408, height=382, props={"fill": "#00000000"})
    fc.instantiate(fnd.top_bar, body2, 11, 5, name="Top Bar", variant={"Pinned": "False"}, props={"opacity": 0.63})
    place_media_card(fc, fnd, body2, 11, 37, card_opacity=0.35)
    place_pomodoro_card(fc, fnd, body2, 215, 37, card_opacity=0.25)
    _place_system_pill(
        fc, fnd, shell2, 0, 0, 312, "♪ Midnight City",
        battery_state="20%", wifi_state="Off", status_state="Playing", name="Pill Bar", opacity=0.37,
    )

    # 3. Single Bento HUD Hover (408×382, Unpinned)
    s3 = screen_for(
        "Flow J · 3. Bento HUD Hover",
        "3. Bento HUD Hover (408×382 · Unpinned)",
        "4px top + 32px Top Bar (y=5..37) + 336px Bento (y=37..373) + 8px bottom · Click Pin or Super+N",
        1040,
        screen_y,
    )
    draw_bento_shell(fc, fnd, s3, 26, 12, "Notch Shell · Hover", True, pinned=False)

    # 4. Pin Toggle Active (408×382, Quiet 1px Amber Border + Active Pin Icon)
    s4 = screen_for(
        "Flow J · 4. Pin Toggle Active",
        "4. Pinned State (408×382 · Quiet 1px Amber Border + Active Pin Icon)",
        "No 16px PINNED strip or text badge · Click Bluetooth (28×28) → Popover",
        1540,
        screen_y,
    )
    draw_bento_shell(fc, fnd, s4, 26, 12, "Notch Shell · Pinned", True, pinned=True)

    # Row 2: Bluetooth Popover & Collapse Reset
    row2_y = screen_y + 500

    # 5. Top-Bar Bluetooth Popover (anchored below Top Bar)
    s5 = screen_for(
        "Flow J · 5. Bluetooth Popover",
        "5. Top-Bar Bluetooth Popover (180ms Open / 150ms Close)",
        "Single-level BlueZ popover below Top Bar · Esc closes popover first",
        40,
        row2_y,
    )
    draw_bento_shell(fc, fnd, s5, 26, 12, "Notch Shell · BT Popover", True, pinned=True)
    fc.instantiate(fnd.system_popover, s5, 198, 54, name="Bluetooth Popover", variant={"Type": "Bluetooth"})

    # 6. Collapse Reset (0ms popdown_all)
    s6 = screen_for(
        "Flow J · 6. Collapse Reset",
        "6. Collapse Reset (popdown_all() → Pill Reforms)",
        "Esc/leave closes popovers & collapses · pill_bar op=0→1 (p:0.35→0)",
        540,
        row2_y,
    )
    shell6 = fc.node(
        "frame", parent=s6, name="Notch Shell · Collapsing", x=84, y=12, width=292, height=154,
        props={"fill": SHELL_BG, "stroke": SHELL_BORDER, "strokeWeight": 1, "cornerRadius": 18, "clip": True},
    )
    body6 = fc.node("frame", parent=shell6, name="Expanded Body (Collapse)", x=0, y=0, width=408, height=382, props={"fill": "#00000000"})
    fc.instantiate(fnd.top_bar, body6, 11, 5, name="Top Bar", variant={"Pinned": "False"}, props={"opacity": 0.25})
    place_media_card(fc, fnd, body6, 11, 37, card_opacity=0.15)
    _place_system_pill(
        fc, fnd, shell6, 0, 0, 292, "♪ Midnight City",
        battery_state="20%", wifi_state="Off", status_state="Playing", name="Pill Bar", opacity=0.45,
    )

    fc.flow_add(j_screens["Flow J · 1. Pill Abnormal"], "Flow J · v0.4.1 Single Bento HUD & Top Bar")
    fc.interact(j_screens["Flow J · 1. Pill Abnormal"], {"type": "onClick"}, j_screens["Flow J · 2. Pill→TopBar Morph"], 160, SPRING_360)
    fc.interact(j_screens["Flow J · 2. Pill→TopBar Morph"], {"type": "afterDelay", "ms": 180}, j_screens["Flow J · 3. Bento HUD Hover"], 200, SPRING_360)
    fc.interact(j_screens["Flow J · 3. Bento HUD Hover"], {"type": "onClick"}, j_screens["Flow J · 4. Pin Toggle Active"], 160, "easeOut")
    fc.interact(j_screens["Flow J · 4. Pin Toggle Active"], {"type": "onClick"}, j_screens["Flow J · 5. Bluetooth Popover"], 180, "easeOut")
    fc.interact(j_screens["Flow J · 5. Bluetooth Popover"], {"type": "keyPress", "key": "Escape"}, j_screens["Flow J · 6. Collapse Reset"], 160, SPRING_360)
    fc.interact(j_screens["Flow J · 6. Collapse Reset"], {"type": "afterDelay", "ms": 200}, j_screens["Flow J · 1. Pill Abnormal"], 160, SPRING_360)


def build() -> None:
    fc = FigCraft()
    try:
        fnd = build_page1_foundations(fc)
        build_page2_bento_hud(fc, fnd)
        build_page3_pomodoro_concept(fc, fnd)
        build_page4_motion_prototype(fc, fnd)
        build_page4_flow_i(fc, fnd)
        build_page4_flow_j(fc, fnd)

        fc.save()
        print(f"Generated {OUT}")
    finally:
        fc.close()


if __name__ == "__main__":
    build()
