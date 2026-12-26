"""Builds every visual asset of the app. Run headless:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P art/build_assets.py

Writes meshes, the studio reflections and a small icon to crates/app/assets, the
icon to art/icon.png and the editable scene to art/cube.blend.
"""

import math
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

ROOT = Path(__file__).resolve().parent.parent
ART = ROOT / "art"
MODELS = ROOT / "crates/app/assets/models"
TEXTURES = ROOT / "crates/app/assets/textures"

# One cubie cell is one unit wide.
BODY_SIZE = 0.985
BODY_BEVEL = 0.085
TILE_SIZE = 0.86
TILE_CORNER = 0.17
TILE_HEIGHT = 0.026
TILE_BEVEL = 0.014

# Blender axes: x right, -y towards the viewer, z up.
STICKERS = {
    (0, 0, 1): "F5F3EE",  # U white
    (1, 0, 0): "CC1B2C",  # R red
    (0, -1, 0): "0FA04C",  # F green
    (0, 0, -1): "FFD31A",  # D yellow
    (-1, 0, 0): "FF7512",  # L orange
    (0, 1, 0): "1553D1",  # B blue
}
PLASTIC = "17131C"


def linear(hex_color):
    channels = [int(hex_color[i : i + 2], 16) / 255 for i in (0, 2, 4)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 128
    scene.cycles.use_denoising = True
    preferences = bpy.context.preferences.addons["cycles"].preferences
    preferences.compute_device_type = "METAL"
    preferences.get_devices()
    for device in preferences.devices:
        device.use = device.type == "METAL"
    scene.cycles.device = "GPU"
    return scene


def add_object(name, bm, smooth=True):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    if smooth:
        mesh.shade_smooth()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def bevel(obj, width, segments, angle=math.radians(40)):
    modifier = obj.modifiers.new("Bevel", "BEVEL")
    modifier.width = width
    modifier.segments = segments
    modifier.limit_method = "ANGLE"
    modifier.angle_limit = angle
    # Keeps the flat sides flat while the rounded edges stay smooth.
    modifier.harden_normals = True


def make_body():
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=BODY_SIZE)
    obj = add_object("body", bm)
    bevel(obj, BODY_BEVEL, 5)
    return obj


def make_tile():
    """A rounded plate lying in the xy plane, facing +z."""
    bm = bmesh.new()
    inner = TILE_SIZE / 2 - TILE_CORNER
    outline = []
    for quadrant in range(4):
        corner = Vector((inner, inner, 0))
        corner.rotate(Euler((0, 0, quadrant * math.pi / 2)))
        for step in range(9):
            angle = quadrant * math.pi / 2 + step / 8 * math.pi / 2
            offset = Vector((math.cos(angle), math.sin(angle), 0)) * TILE_CORNER
            # Sunk a little so that no gap shows between plate and body.
            outline.append(corner + offset + Vector((0, 0, -0.01)))
    bottom = [bm.verts.new(p) for p in outline]
    top = [bm.verts.new(p + Vector((0, 0, TILE_HEIGHT + 0.01))) for p in outline]
    bm.faces.new(top)
    for i in range(len(outline)):
        j = (i + 1) % len(outline)
        bm.faces.new((bottom[i], bottom[j], top[j], top[i]))
    obj = add_object("tile", bm)
    bevel(obj, TILE_BEVEL, 3)
    return obj


def make_core():
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=32, v_segments=16, radius=0.7)
    return add_object("core", bm)


def make_backdrop():
    """An infinity cove: floor and wall joined by a wide curve."""
    radius, floor_to, height, half_width = 12.0, 7.0, 40.0, 70.0
    profile = [(-30.0, 0.0), (floor_to, 0.0)]
    for step in range(1, 49):
        angle = step / 48 * math.pi / 2
        profile.append(
            (floor_to + radius * math.sin(angle), radius * (1 - math.cos(angle)))
        )
    profile.append((floor_to + radius, height))
    bm = bmesh.new()
    # Any mapping will do: the app only needs one to attach a plain texture.
    bm.loops.layers.uv.new()
    left = [bm.verts.new((-half_width, y, z)) for y, z in profile]
    right = [bm.verts.new((half_width, y, z)) for y, z in profile]
    for i in range(len(profile) - 1):
        bm.faces.new((left[i], right[i], right[i + 1], left[i + 1]))
    obj = add_object("backdrop", bm)
    # Exact normals of the profile. Averaging the neighbouring faces would tilt
    # them on the large floor and leave visible bands.
    normals = []
    for vertex in obj.data.vertices:
        along = min(max((vertex.co.y - floor_to) / radius, 0), 1)
        angle = math.asin(along) if vertex.co.z < radius else math.pi / 2
        normals.append((0, -math.sin(angle), math.cos(angle)))
    obj.data.normals_split_custom_set_from_vertices(normals)
    return obj


def export(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.export_scene.gltf(
        filepath=str(MODELS / f"{obj.name}.glb"),
        use_selection=True,
        export_apply=True,
        export_yup=True,
        export_materials="NONE",
        export_texcoords=bool(obj.data.uv_layers),
        export_animations=False,
    )


def emitter(name, location, size, strength, color=(1, 1, 1)):
    """A softbox: a glowing rectangle facing the cube."""
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=0.5)
    obj = add_object(name, bm, smooth=False)
    obj.location = location
    obj.scale = (size[0], size[1], 1)
    obj.rotation_euler = (-Vector(location)).to_track_quat("Z", "Y").to_euler()
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    # Brightest in the middle, like fabric with a lamp behind it.
    coordinates = nodes.new("ShaderNodeTexCoord")
    falloff = nodes.new("ShaderNodeTexGradient")
    falloff.gradient_type = "QUADRATIC_SPHERE"
    ramp = nodes.new("ShaderNodeMapRange")
    ramp.inputs["To Min"].default_value = 0.45 * strength
    ramp.inputs["To Max"].default_value = 1.6 * strength
    emission = nodes.new("ShaderNodeEmission")
    emission.inputs["Color"].default_value = (*color, 1)
    output = nodes.new("ShaderNodeOutputMaterial")
    links.new(coordinates.outputs["Object"], falloff.inputs["Vector"])
    links.new(falloff.outputs["Fac"], ramp.inputs["Value"])
    links.new(ramp.outputs["Result"], emission.inputs["Strength"])
    links.new(emission.outputs["Emission"], output.inputs["Surface"])
    obj.data.materials.append(material)
    return obj


KEY_LOCATION = Vector((-6.0, -9.5, 8.0))


def make_studio():
    return [
        emitter("key softbox", KEY_LOCATION, (8, 5), 12.0, (1.0, 0.97, 0.92)),
        emitter("fill softbox", (10.0, -5.5, 3.0), (4, 9), 7.5, (0.90, 0.93, 1.0)),
        emitter("top softbox", (1.5, 3.0, 11.0), (9, 3), 5.0),
        emitter("rim strip", (7.0, 9.0, 4.0), (1.2, 9), 5.0, (0.93, 0.88, 1.0)),
        emitter("low card", (0.0, -10.0, -5.0), (12, 2.5), 1.2, (0.95, 0.88, 1.0)),
    ]


def set_world(color, strength):
    world = bpy.data.worlds.new("studio")
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (*color, 1)
    background.inputs["Strength"].default_value = strength
    bpy.context.scene.world = world


def render_pixels(scene, path):
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(str(path))
    width, height = image.size
    pixels = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(height, width, 4)  # bottom row first


def bake_reflections(scene, face_size=256):
    """Renders the studio as a panorama and resamples it to a cubemap.

    The result is raw little-endian RGBA half floats, six square faces in the
    order +x -x +y -y +z -z, ready to be uploaded as a texture.
    """
    camera = bpy.data.objects.new("panorama", bpy.data.cameras.new("panorama"))
    scene.collection.objects.link(camera)
    camera.data.type = "PANO"
    camera.data.panorama_type = "EQUIRECTANGULAR"
    camera.rotation_euler = (math.pi / 2, 0, 0)  # looks along +y
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = 2048, 1024
    scene.render.film_transparent = False
    settings = scene.render.image_settings
    settings.file_format = "OPEN_EXR"
    settings.color_depth = "32"
    scratch = Path(bpy.app.tempdir) / "panorama.exr"
    panorama = render_pixels(scene, scratch)[..., :3]
    height, width, _ = panorama.shape

    t = (np.arange(face_size) + 0.5) / face_size * 2 - 1
    s, v = np.meshgrid(t, t)
    one = np.ones_like(s)
    # Direction through each texel in the texture's own left-handed frame.
    faces = [
        (one, -v, -s),
        (-one, -v, s),
        (s, one, v),
        (s, -one, -v),
        (s, -v, one),
        (-s, -v, -one),
    ]
    cubemap = np.ones((6, face_size, face_size, 4), dtype=np.float16)
    total, weighted = 0.0, np.zeros(3)
    for index, (x, y, z) in enumerate(faces):
        length = np.sqrt(x * x + y * y + z * z)
        # Bevy samples with z negated, then its world is y up and Blender's z up.
        world = np.stack([x, z, y], axis=-1) / length[..., None]
        # The panorama is centred on +y with +x to the right.
        longitude = np.arctan2(world[..., 0], world[..., 1])
        latitude = np.arcsin(np.clip(world[..., 2], -1, 1))
        column = (longitude / (2 * np.pi) + 0.5) * width - 0.5
        row = (latitude / np.pi + 0.5) * height - 0.5
        c0, r0 = np.floor(column).astype(int), np.floor(row).astype(int)
        fc, fr = (column - c0)[..., None], (row - r0)[..., None]
        sample = lambda r, c: panorama[np.clip(r, 0, height - 1), c % width]
        color = (sample(r0, c0) * (1 - fc) + sample(r0, c0 + 1) * fc) * (1 - fr) + (
            sample(r0 + 1, c0) * (1 - fc) + sample(r0 + 1, c0 + 1) * fc
        ) * fr
        cubemap[index, ..., :3] = color
        bright = color.sum(axis=-1)
        bright = np.where(bright > 0.8 * panorama.sum(axis=-1).max(), bright, 0)
        total += bright.sum()
        weighted += (world * bright[..., None]).sum(axis=(0, 1))

    # The brightest spot must be where the key light is, or an axis is flipped.
    found = Vector(weighted / total).normalized()
    error = math.degrees(found.angle(KEY_LOCATION))
    print(f"key light found {error:.1f} degrees from where it should be")
    assert error < 8
    (TEXTURES / "studio.rgba16f").write_bytes(cubemap.tobytes())
    bpy.data.objects.remove(camera)


def plastic(name, hex_color, roughness):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*linear(hex_color), 1)
    shader.inputs["Roughness"].default_value = roughness
    return material


def build_cube(body, tile):
    """The whole cube with its top layer partly turned, for the icon."""
    black = plastic("plastic", PLASTIC, 0.35)
    colors = {n: plastic(f"sticker {c}", c, 0.22) for n, c in STICKERS.items()}
    layer = Matrix.Rotation(math.radians(-28), 4, "Z")
    parts = []
    for x in (-1, 0, 1):
        for y in (-1, 0, 1):
            for z in (-1, 0, 1):
                place = Matrix.Translation((x, y, z))
                if z == 1:
                    place = layer @ place
                meshes = [(body, black, Matrix.Identity(4))]
                for normal, material in colors.items():
                    if Vector(normal).dot((x, y, z)) == 1:
                        turn = Vector(normal).to_track_quat("Z", "Y").to_matrix().to_4x4()
                        lift = Matrix.Translation(Vector(normal) * BODY_SIZE / 2)
                        meshes.append((tile, material, lift @ turn))
                for source, material, local in meshes:
                    part = source.copy()
                    part.data = source.data.copy()
                    part.data.materials.clear()
                    part.data.materials.append(material)
                    part.matrix_world = place @ local
                    bpy.context.scene.collection.objects.link(part)
                    parts.append(part)
    return parts


def render_icon(scene, size=1024):
    camera = bpy.data.objects.new("icon camera", bpy.data.cameras.new("icon camera"))
    scene.collection.objects.link(camera)
    camera.data.lens = 85
    camera.location = Vector((6.6, -9.4, 7.4)) * 1.12
    camera.rotation_euler = (-camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.exposure = 0.45
    settings = scene.render.image_settings
    settings.file_format = "PNG"
    settings.color_mode = "RGBA"
    settings.color_depth = "8"
    cube = render_pixels(scene, Path(bpy.app.tempdir) / "icon.png")

    # macOS icon shape: a rounded square on a transparent margin.
    axis = np.arange(size) + 0.5 - size / 2
    x, y = np.meshgrid(axis, axis)
    half, radius = 412.0, 186.0
    qx, qy = np.abs(x) - half + radius, np.abs(y) - half + radius
    distance = (
        np.hypot(np.maximum(qx, 0), np.maximum(qy, 0))
        + np.minimum(np.maximum(qx, qy), 0)
        - radius
    )
    mask = np.clip(0.5 - distance, 0, 1)[..., None]
    up = np.clip((y / half + 1) / 2, 0, 1)[..., None]
    low, high = (np.array([int(c[i : i + 2], 16) / 255 for i in (0, 2, 4)]) for c in ("3A2B4F", "8C74A8"))
    background = low + (high - low) * up
    alpha = cube[..., 3:4]
    icon = np.ones((size, size, 4), dtype=np.float32)
    icon[..., :3] = cube[..., :3] * alpha + background * (1 - alpha)
    icon[..., 3:4] = mask
    save_png(icon, ART / "icon.png")


def save_png(pixels, path):
    height, width, _ = pixels.shape
    image = bpy.data.images.new(path.stem, width, height, alpha=True)
    image.pixels.foreach_set(pixels.ravel())
    image.filepath_raw = str(path)
    image.file_format = "PNG"
    image.save()


def shrink_icon(size=256):
    """The icon as the About dialog shows it, twice as large for Retina."""
    image = bpy.data.images.load(str(ART / "icon.png"))
    full = image.size[0]
    pixels = np.empty(full * full * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    step = full // size
    blocks = pixels.reshape(size, step, size, step, 4)
    alpha = blocks[..., 3:4]
    small = np.ones((size, size, 4), dtype=np.float32)
    small[..., 3:4] = alpha.mean(axis=(1, 3))
    small[..., :3] = (blocks[..., :3] * alpha).sum(axis=(1, 3)) / np.maximum(
        alpha.sum(axis=(1, 3)), 1e-6
    )
    save_png(small, TEXTURES / "icon.png")


def main():
    MODELS.mkdir(parents=True, exist_ok=True)
    TEXTURES.mkdir(parents=True, exist_ok=True)
    scene = reset()

    body, tile, core, backdrop = make_body(), make_tile(), make_core(), make_backdrop()
    for obj in (body, tile, core, backdrop):
        export(obj)
        obj.hide_render = True
        obj.hide_set(True)

    make_studio()
    set_world(linear("5B4A70"), 0.35)
    bake_reflections(scene)

    parts = build_cube(body, tile)
    for part in parts:
        part.hide_render = False
        part.hide_set(False)
    render_icon(scene)
    shrink_icon()
    bpy.ops.wm.save_as_mainfile(filepath=str(ART / "cube.blend"), compress=True)


if __name__ == "__main__":
    main()
