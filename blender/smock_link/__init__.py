# SPDX-License-Identifier: GPL-3.0-or-later
"""Smock Link: one button sends the chosen model to Smock; the paint shows up on it here while you paint."""
bl_info = {
    "name": "Smock Link",
    "author": "Smock",
    "version": (0, 1, 0),
    "blender": (4, 0, 0),
    "location": "3D View > Header, and the N sidebar > Smock",
    "description": "Paint on your model in Smock and watch it appear here",
    "category": "Paint",
}

import json
import os
import queue
import socket
import struct
import subprocess
import sys
import threading
import time
import uuid

import bmesh
import bpy
import numpy as np
from bpy.app.handlers import persistent

MAPS = ("color", "orm", "normal", "glow")
TEXTS = {
    "vi": {
        "Paint in Smock": "Vẽ trong Smock",
        "Send the chosen model to Smock and paint on it": "Gửi model đang chọn sang Smock để vẽ",
        "Choose a model first": "Hãy chọn một model trước",
        "Smock was not found. Choose where it is in the add-on's settings": "Không tìm thấy Smock. Hãy chỉ chỗ của nó trong phần cài đặt add-on",
        "Smock did not answer. Open it and try again": "Smock chưa trả lời. Hãy mở nó rồi thử lại",
        "Connected: paint shows up here": "Đã nối: vẽ tới đâu hiện tới đó",
        "Not connected": "Chưa nối",
        "Stop": "Ngắt",
        "Send changes by itself": "Tự gửi khi sửa model",
        "The Smock app": "App Smock",
    }
}


def tr(text):
    lang = (bpy.app.translations.locale or "")[:2]
    if state.lang:
        lang = state.lang
    return TEXTS.get(lang, {}).get(text, text)


# ---- finding the app ----

def folders():
    """Where the app leaves word of itself."""
    out = []
    if sys.platform == "win32":
        out.append(os.path.join(os.environ.get("LOCALAPPDATA", ""), "Smock"))
    else:
        run = os.environ.get("XDG_RUNTIME_DIR")
        if run:
            out.append(os.path.join(run, "smock"))
        out.append(os.path.join(os.path.expanduser("~"), ".cache", "smock"))
    return out


def word():
    for d in folders():
        try:
            with open(os.path.join(d, "link.json"), encoding="utf-8") as f:
                return json.load(f)
        except (OSError, ValueError):
            pass
    return None


def app_path():
    pref = bpy.context.preferences.addons.get(__package__)
    if pref and pref.preferences.app and os.path.isfile(bpy.path.abspath(pref.preferences.app)):
        return bpy.path.abspath(pref.preferences.app)
    w = word()
    if w and os.path.isfile(w.get("exe", "")):
        return w["exe"]
    home = os.path.expanduser("~")
    if sys.platform == "win32":
        tries = [os.path.join(os.environ.get("LOCALAPPDATA", ""), "Programs", "Smock", "Smock.exe")]
    else:
        tries = [os.path.join(home, ".local", "bin", "smock"), "/usr/bin/smock", "/usr/local/bin/smock"]
    return next((p for p in tries if os.path.isfile(p)), None)


# ---- the line itself: two threads, so that Blender never waits for the net ----

class Line:
    def __init__(self, sock):
        self.sock = sock
        self.inbox = queue.Queue()
        self.outbox = queue.Queue()
        self.alive = True
        threading.Thread(target=self.read, daemon=True).start()
        threading.Thread(target=self.write, daemon=True).start()

    def exactly(self, n):
        buf = bytearray(n)
        view, at = memoryview(buf), 0
        while at < n:
            k = self.sock.recv_into(view[at:], n - at)
            if not k:
                raise ConnectionError
            at += k
        return buf

    def read(self):
        try:
            while self.alive:
                a, b = struct.unpack("<II", self.exactly(8))
                head = json.loads(bytes(self.exactly(a)).decode())
                self.inbox.put((head, self.exactly(b)))
        except (OSError, ValueError, ConnectionError):
            pass
        self.alive = False

    def write(self):
        try:
            while True:
                head, parts = self.outbox.get()
                if head is None:
                    break
                h = json.dumps(head).encode()
                self.sock.sendall(struct.pack("<II", len(h), sum(len(p) for p in parts)) + h)
                for p in parts:
                    self.sock.sendall(p)
        except OSError:
            pass
        self.close()

    def send(self, head, parts=()):
        self.outbox.put((head, [memoryview(p).cast("B") if not isinstance(p, bytes) else p for p in parts]))

    def close(self):
        self.alive = False
        try:
            self.sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
        self.sock.close()


def connect():
    w = word()
    if not w:
        return None
    try:
        s = socket.create_connection(("127.0.0.1", w["port"]), timeout=0.6)
        s.settimeout(None)
        s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    except (OSError, KeyError):
        return None
    line = Line(s)
    line.send({"op": "hello", "token": w.get("token", ""), "blender": bpy.app.version_string})
    return line


class State:
    line = None
    lang = None
    id = None
    """Names of the linked objects."""
    objects = ()
    sent = {}
    dirty_at = 0.0
    wait_until = 0.0
    problem = ""
    images = {}
    """Pixels as they came from the app, one array per map."""
    pixels = {}
    fresh = {}
    cost = 0.0
    applied_at = 0.0
    busy_at = 0.0
    stats = None


state = State()


# ---- the model, on its way out ----

def linked():
    return [o for o in (bpy.data.objects.get(n) for n in state.objects) if o and o.type == "MESH"]


def read_mesh(ob):
    """What the app needs to know of a mesh: places, corners, triangles, directions, the UV layout."""
    me = ob.data
    if ob.mode == "EDIT":
        # What is being edited lives elsewhere; a copy has all of it, the UV layout too.
        copy = bpy.data.meshes.new(".smock")
        try:
            bmesh.from_edit_mesh(me).to_mesh(copy)
            return arrays(copy)
        finally:
            bpy.data.meshes.remove(copy)
    return arrays(me)


def arrays(me):
    me.calc_loop_triangles()
    nv, nl, nt = len(me.vertices), len(me.loops), len(me.loop_triangles)
    co = np.empty(nv * 3, np.float32)
    me.vertices.foreach_get("co", co)
    corner = np.empty(nl, np.int32)
    me.loops.foreach_get("vertex_index", corner)
    tris = np.empty(nt * 3, np.int32)
    me.loop_triangles.foreach_get("loops", tris)
    normals = np.empty(nl * 3, np.float32)
    if bpy.app.version >= (4, 1, 0):
        me.corner_normals.foreach_get("vector", normals)
    else:
        me.calc_normals_split()
        me.loops.foreach_get("normal", normals)
    layer = me.uv_layers.active
    uv = np.empty(0, np.float32)
    if layer:
        uv = np.empty(nl * 2, np.float32)
        layer.data.foreach_get("uv", uv)
    return co, corner, tris, normals, uv


def mark(ob, parts):
    m = np.array(ob.matrix_world, np.float32)
    return hash(tuple(hash(p.tobytes()) for p in parts) + (m.tobytes(),))


def title(obs):
    """What to call the painting: the rig they hang on, the file, or the object itself."""
    if len(obs) > 1:
        for ob in obs:
            top = ob.parent or next((m.object for m in ob.modifiers if m.type == "ARMATURE" and m.object), None)
            if top and top.name.split(".")[0] not in ("Armature", "Empty", "Rig"):
                return top.name
        if bpy.data.filepath:
            return bpy.path.display_name_from_filepath(bpy.data.filepath)
    return obs[0].name


def send_model(new=False):
    obs = linked()
    if not obs or not state.line or not state.line.alive:
        return False
    items, blobs, marks = [], [], {}
    for ob in obs:
        parts = read_mesh(ob)
        marks[ob.name] = mark(ob, parts)
        co, corner, tris, normals, uv = parts
        items.append({"name": ob.name, "verts": len(co) // 3, "loops": len(corner), "tris": len(tris) // 3, "uv": len(uv) > 0,
                      "matrix": [float(v) for row in ob.matrix_world for v in row]})
        blobs += [co, corner, tris, normals, uv]
    if not new and marks == state.sent:
        return False
    state.sent = marks
    pic = None if not new else picture_of(obs[0])
    head = {"op": "model", "id": state.id, "name": title(obs), "new": new, "objects": items, "blend": bpy.data.filepath}
    if pic is not None:
        w, h, px = pic
        head["picture"] = [w, h]
        blobs.append(px)
    state.line.send(head, blobs)
    return True


def picture_of(ob):
    """The picture the model already wears, so that nothing painted before is lost."""
    for slot in ob.material_slots:
        tree = slot.material and slot.material.node_tree
        if not tree:
            continue
        for node in tree.nodes:
            if node.type == "BSDF_PRINCIPLED" and node.inputs["Base Color"].is_linked:
                src = node.inputs["Base Color"].links[0].from_node
                if src.type == "TEX_IMAGE" and src.image and src.image.size[0] > 0:
                    w, h = src.image.size
                    px = np.empty(w * h * 4, np.float32)
                    src.image.pixels.foreach_get(px)
                    px = (px.reshape(h, w, 4)[::-1] * 255.0 + 0.5).clip(0, 255).astype(np.uint8)
                    return w, h, np.ascontiguousarray(px)
    return None


# ---- the paint, on its way in ----

def image_for(kind, w, h, name):
    """The picture in Blender that shows one of the maps."""
    key = f"{name} {kind}" if kind != "color" else name
    img = state.images.get(kind)
    try:
        ok = img is not None and img.name and tuple(img.size) == (w, h)
    except ReferenceError:
        ok = False
    if not ok:
        img = next((i for i in bpy.data.images if i.get("smock") == f"{state.id}:{kind}"), None)
        if img is None:
            img = bpy.data.images.new(key, w, h, alpha=False, float_buffer=False, is_data=kind in ("orm", "normal"))
            img["smock"] = f"{state.id}:{kind}"
        elif tuple(img.size) != (w, h):
            img.scale(w, h)
        if kind in ("orm", "normal"):
            img.colorspace_settings.name = "Non-Color"
        state.images[kind] = img
    return img


def material_for(ob):
    """One material that wears all the maps. Those the model had stay in the file."""
    mat = next((m for m in bpy.data.materials if m.get("smock") == state.id), None)
    if mat is None:
        mat = bpy.data.materials.new(title(linked()))
        mat["smock"] = state.id
        mat.use_nodes = True
    if not ob.data.materials:
        ob.data.materials.append(mat)
    for i, m in enumerate(ob.data.materials):
        if m is not mat:
            if m is not None:
                m.use_fake_user = True
            ob.data.materials[i] = mat
    return mat


def wire(mat):
    """Joins the maps that exist to the material. Leaves everything alone that is there already."""
    tree = mat.node_tree
    bsdf = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None:
        return
    has = {n.get("smock"): n for n in tree.nodes if n.get("smock")}
    spot = {"color": 300, "orm": 0, "normal": -300, "glow": -600}
    first = "color" not in has
    for kind, img in state.images.items():
        node = has.get(kind)
        if node is not None:
            if node.image is not img:
                node.image = img
            continue
        node = tree.nodes.new("ShaderNodeTexImage")
        node["smock"] = kind
        node.image = img
        node.location = (bsdf.location.x - 620, bsdf.location.y + spot[kind])
        if state.stats and state.stats.get("crisp"):
            node.interpolation = "Closest"
        link = tree.links.new
        if kind == "color":
            link(node.outputs["Color"], bsdf.inputs["Base Color"])
            tree.nodes.active = node
        elif kind == "orm":
            sep = tree.nodes.new("ShaderNodeSeparateColor")
            sep.location = (node.location.x + 300, node.location.y)
            link(node.outputs["Color"], sep.inputs[0])
            link(sep.outputs[1], bsdf.inputs["Roughness"])
            link(sep.outputs[2], bsdf.inputs["Metallic"])
        elif kind == "normal":
            nm = tree.nodes.new("ShaderNodeNormalMap")
            nm.location = (node.location.x + 300, node.location.y)
            link(node.outputs["Color"], nm.inputs["Color"])
            link(nm.outputs["Normal"], bsdf.inputs["Normal"])
        elif kind == "glow":
            name = "Emission Color" if "Emission Color" in bsdf.inputs else "Emission"
            link(node.outputs["Color"], bsdf.inputs[name])
            if "Emission Strength" in bsdf.inputs:
                bsdf.inputs["Emission Strength"].default_value = 1.0
    if first and "color" in state.images:
        if "orm" not in state.images:
            bsdf.inputs["Roughness"].default_value = 0.8
        for area in (a for w in bpy.context.window_manager.windows for a in w.screen.areas if a.type == "VIEW_3D"):
            for space in area.spaces:
                if space.type == "VIEW_3D" and space.shading.type == "SOLID":
                    # The light view shows the picture too, and costs next to nothing.
                    space.shading.color_type = "TEXTURE"


def take_tiles(head, data):
    kind, (w, h) = head["map"], head["size"]
    px = state.pixels.get(kind)
    if px is None or px.shape[:2] != (h, w):
        # As Blender takes them: numbers from 0 to 1, the lowest row first. Very large ones are kept small.
        px = state.pixels[kind] = np.zeros((h, w, 4), np.float32 if w * h <= 2048 * 2048 else np.uint8)
        px[..., 3] = 255 if px.dtype == np.uint8 else 1.0
    at = 0
    data = np.frombuffer(data, np.uint8)
    for x, y, tw, th in head["rects"]:
        n = tw * th * 4
        part = data[at:at + n].reshape(th, tw, 4)[::-1]
        px[h - y - th:h - y, x:x + tw] = part if px.dtype == np.uint8 else part * np.float32(1.0 / 255.0)
        at += n
    state.fresh[kind] = head.get("t")
    state.stats = {"crisp": head.get("crisp", False)}


def show():
    """Puts what came in into Blender's pictures."""
    obs = linked()
    if not obs:
        state.fresh.clear()
        return
    t0 = time.perf_counter()
    for kind in list(state.fresh):
        px = state.pixels[kind]
        h, w = px.shape[:2]
        img = image_for(kind, w, h, title(obs))
        img.pixels.foreach_set((px if px.dtype == np.float32 else px * np.float32(1.0 / 255.0)).ravel())
        img.update()
        # Without this the rendered views keep the picture they had already finished.
        img.update_tag()
        t = state.fresh.pop(kind)
        if t:
            state.line.send({"op": "shown", "t": t})
    for ob in obs:
        mat = material_for(ob)
    wire(mat)
    state.cost = time.perf_counter() - t0
    state.applied_at = time.perf_counter()
    for w in bpy.context.window_manager.windows:
        for a in w.screen.areas:
            if a.type in {"VIEW_3D", "IMAGE_EDITOR"}:
                a.tag_redraw()


def corners(ob):
    if ob.mode == "EDIT":
        return sum(len(f.verts) for f in bmesh.from_edit_mesh(ob.data).faces)
    return len(ob.data.loops)


def take_layout(head, data):
    """The app unfolded the model: its layout becomes the model's UV map."""
    uv = np.frombuffer(data, np.float32)
    at = 0
    for item in head["objects"]:
        n = item["loops"] * 2
        ob = bpy.data.objects.get(item["name"])
        if ob and ob.type == "MESH" and corners(ob) == item["loops"]:
            me = ob.data
            if ob.mode == "EDIT":
                # Straight into what is being edited: nobody is thrown out of Edit Mode for this.
                bm = bmesh.from_edit_mesh(me)
                bm.faces.ensure_lookup_table()
                lay = bm.loops.layers.uv.active or bm.loops.layers.uv.new("UVMap")
                flat = uv[at:at + n].reshape(-1, 2).tolist()
                i = 0
                for f in bm.faces:
                    for loop in f.loops:
                        loop[lay].uv = flat[i]
                        i += 1
                bmesh.update_edit_mesh(me, loop_triangles=False, destructive=False)
            else:
                layer = me.uv_layers.active or me.uv_layers.new(name="UVMap")
                layer.data.foreach_set("uv", uv[at:at + n])
                me.update()
            state.sent[ob.name] = mark(ob, read_mesh(ob))
        at += n


# ---- the clock ----

def tick():
    line = state.line
    if line is None:
        return None
    now = time.perf_counter()
    while True:
        try:
            head, data = line.inbox.get_nowait()
        except queue.Empty:
            break
        state.busy_at = now
        op = head.get("op")
        if op == "tiles":
            take_tiles(head, data)
        elif op == "layout":
            take_layout(head, data)
        elif op == "welcome":
            state.lang = head.get("lang")
        elif op == "bye":
            line.close()
    # Never more than a third of Blender's time.
    if state.fresh and now - state.applied_at > state.cost * 2:
        show()
    if not line.alive:
        stop()
        return None
    if state.dirty_at and now > state.dirty_at and auto():
        state.dirty_at = 0.0
        if not dragging():
            send_model()
        else:
            state.dirty_at = now + 0.15
    if state.fresh or now - state.busy_at < 1.0:
        return 0.01
    return 0.04


def auto():
    p = bpy.context.preferences.addons.get(__package__)
    return not p or p.preferences.auto


def dragging():
    """While something is pulled about in Blender the shape changes many times a second; wait for its end."""
    return any(getattr(w, "modal_operators", ()) for w in bpy.context.window_manager.windows)


def stop():
    if state.line:
        state.line.close()
    state.line = None
    state.objects = ()
    redraw()


def redraw():
    for w in bpy.context.window_manager.windows:
        for a in w.screen.areas:
            if a.type == "VIEW_3D":
                a.tag_redraw()


@persistent
def changed(scene, graph):
    if not state.line or not state.objects:
        return
    for u in graph.updates:
        if (u.is_updated_geometry or u.is_updated_transform) and isinstance(u.id, bpy.types.Object) and u.id.name in state.objects:
            state.dirty_at = time.perf_counter() + 0.12
            return


@persistent
def keep(*_):
    """The paint is saved inside the .blend, so it opens anywhere."""
    for img in bpy.data.images:
        if img.get("smock") and img.is_dirty:
            img.pack()


@persistent
def undone(*_):
    """Blender's own undo knows nothing of the paint: show it again as it is."""
    if state.line and state.objects:
        for kind in state.pixels:
            state.fresh.setdefault(kind, None)
        state.dirty_at = time.perf_counter() + 0.05


@persistent
def loaded(*_):
    if state.line:
        stop()


# ---- the button ----

class SMOCK_OT_paint(bpy.types.Operator):
    bl_idname = "smock.paint"
    bl_label = "Paint in Smock"
    bl_description = "Send the chosen model to Smock and paint on it"

    timer = None
    until = 0.0

    @classmethod
    def poll(cls, context):
        return any(o.type == "MESH" for o in context.selected_objects) or (context.object and context.object.type == "MESH")

    def begin(self, context):
        obs = [o for o in context.selected_objects if o.type == "MESH"] or [context.object]
        if context.object in obs:
            obs.sort(key=lambda o: o is not context.object)
        first = obs[0]
        old = first.get("smock")
        if not old:
            old = uuid.uuid4().hex
        for o in obs:
            o["smock"] = old
        state.id = old
        state.objects = tuple(o.name for o in obs)
        state.images, state.pixels, state.fresh, state.sent = {}, {}, {}, {}
        send_model(new=True)
        if not bpy.app.timers.is_registered(tick):
            bpy.app.timers.register(tick)

    def invoke(self, context, event):
        if state.line and state.line.alive:
            self.begin(context)
            return {"FINISHED"}
        state.line = connect()
        if state.line:
            self.begin(context)
            return {"FINISHED"}
        app = app_path()
        if not app:
            self.report({"ERROR"}, tr("Smock was not found. Choose where it is in the add-on's settings"))
            return {"CANCELLED"}
        kw = {"creationflags": 0x00000008 | 0x00000200} if sys.platform == "win32" else {"start_new_session": True}
        env = {k: v for k, v in os.environ.items() if k not in {"LD_LIBRARY_PATH", "PYTHONPATH", "PYTHONHOME"}}
        subprocess.Popen([app], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env, **kw)
        self.until = time.perf_counter() + 20
        self.timer = context.window_manager.event_timer_add(0.1, window=context.window)
        context.window_manager.modal_handler_add(self)
        return {"RUNNING_MODAL"}

    def execute(self, context):
        return self.invoke(context, None)

    def modal(self, context, event):
        if event.type != "TIMER":
            return {"PASS_THROUGH"}
        state.line = connect()
        done = state.line is not None
        if not done and time.perf_counter() < self.until:
            return {"PASS_THROUGH"}
        context.window_manager.event_timer_remove(self.timer)
        if not done:
            self.report({"ERROR"}, tr("Smock did not answer. Open it and try again"))
            return {"CANCELLED"}
        self.begin(context)
        return {"FINISHED"}


class SMOCK_OT_stop(bpy.types.Operator):
    bl_idname = "smock.stop"
    bl_label = "Stop"
    bl_description = "Ends the line to Smock. The paint stays"

    def execute(self, context):
        stop()
        return {"FINISHED"}


def button(self, context):
    if context.mode in {"OBJECT", "EDIT_MESH"}:
        on = state.line is not None and state.line.alive
        self.layout.operator("smock.paint", text=tr("Paint in Smock"), icon="LINKED" if on else "BRUSH_DATA", depress=on)


class SMOCK_PT_panel(bpy.types.Panel):
    bl_label = "Smock"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Smock"

    def draw(self, context):
        c = self.layout.column()
        on = state.line is not None and state.line.alive
        c.scale_y = 1.4
        c.operator("smock.paint", text=tr("Paint in Smock"), icon="BRUSH_DATA")
        c = self.layout.column()
        c.label(text=tr("Connected: paint shows up here") if on else tr("Not connected"), icon="LINKED" if on else "UNLINKED")
        if on:
            c.operator("smock.stop", text=tr("Stop"))
        p = context.preferences.addons.get(__package__)
        if p:
            c.prop(p.preferences, "auto", text=tr("Send changes by itself"))


class SmockPreferences(bpy.types.AddonPreferences):
    bl_idname = __package__
    app: bpy.props.StringProperty(name="The Smock app", subtype="FILE_PATH", description="Only needed when Smock is not found by itself")
    auto: bpy.props.BoolProperty(name="Send changes by itself", default=True, description="When the model's shape changes, send it to Smock. The paint stays on it")

    def draw(self, context):
        self.layout.prop(self, "app", text=tr("The Smock app"))
        self.layout.prop(self, "auto", text=tr("Send changes by itself"))


CLASSES = (SMOCK_OT_paint, SMOCK_OT_stop, SMOCK_PT_panel, SmockPreferences)


ours = False


def register():
    """Does nothing when the button is there already: the app can add it by itself, and so can this file."""
    global ours
    if hasattr(bpy.types, "SMOCK_OT_paint"):
        return
    ours = True
    for c in CLASSES:
        bpy.utils.register_class(c)
    bpy.types.VIEW3D_HT_header.append(button)
    bpy.app.handlers.depsgraph_update_post.append(changed)
    bpy.app.handlers.save_pre.append(keep)
    bpy.app.handlers.load_pre.append(loaded)
    bpy.app.handlers.undo_post.append(undone)
    bpy.app.handlers.redo_post.append(undone)


def unregister():
    global ours
    if not ours:
        return
    ours = False
    stop()
    bpy.app.handlers.redo_post.remove(undone)
    bpy.app.handlers.undo_post.remove(undone)
    bpy.app.handlers.load_pre.remove(loaded)
    bpy.app.handlers.save_pre.remove(keep)
    bpy.app.handlers.depsgraph_update_post.remove(changed)
    bpy.types.VIEW3D_HT_header.remove(button)
    for c in reversed(CLASSES):
        bpy.utils.unregister_class(c)
