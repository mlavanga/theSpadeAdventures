"""Makes the pictures of the surfaces and the plants from photographs, all of them CC0 (assets/LICENSES.md).

    python3 -I tools/surfaces/fetch.py
    python3 -I tools/surfaces/bake.py assets/vendor/surfaces assets/textures [plants moss bark ground stone mud metal planks]

It needs Python with numpy and Pillow, and only whoever changes the pictures needs it: the results are versioned. Every result is one
JPEG: the colours in the upper half, and below them, in grey, the height of the relief or the outline of the leaves. Colours are brought
to the brightness that the light of the game (assets/data/graphics.ron) was tuned for.
"""
import copy
import os
import sys
import numpy as np
from PIL import Image, ImageFilter

SOURCES, OUT, ONLY = sys.argv[1], sys.argv[2], sys.argv[3:]
PICTURE, BORDER = 512, 1 / 16
SUPER = 2                      # drawn at twice the size, then made smaller

def linear(image):
    values = np.asarray(image, np.float32) / 255
    return np.where(values <= 0.04045, values / 12.92, ((values + 0.055) / 1.055) ** 2.4)

def encoded(values):
    values = np.clip(values, 0, 1)
    return np.where(values <= 0.0031308, values * 12.92, 1.055 * values ** (1 / 2.4) - 0.055)

def picture(values):
    return Image.fromarray((encoded(values) * 255 + 0.5).astype(np.uint8))

def source(name):
    return Image.open(f'{SOURCES}/{name}')

def luminance(color):
    return color @ np.array([0.2126, 0.7152, 0.0722], np.float32)

class Atlas:
    """A photograph of leaves with holes."""
    def __init__(self, asset, diffuse='Diffuse', alpha='Alpha', gain=1.0, warmth=(1, 1, 1)):
        color = linear(source(f'{asset}.{diffuse}.2k.jpg').convert('RGB')) * gain * np.array(warmth, np.float32)
        mask = np.asarray(source(f'{asset}.{alpha}.2k.jpg').convert('L'), np.float32) / 255
        # Colours of leaves only, spread over their edges, so that no background shines through.
        self.premultiplied = np.dstack([color * mask[..., None], mask])
        self.parts = parts(mask)
        self.shrink()

    def shrink(self):
        """The same photograph in smaller sizes, for leaves that are drawn small."""
        self.levels = [self.premultiplied]
        while self.levels[-1].shape[0] > 128:
            side = self.levels[-1].shape[0] // 2
            self.levels.append(self.levels[-1].reshape(side, 2, side, 2, 4).mean((1, 3)))

    def evened(self, wide=45):
        """The same photograph with the same mean colour everywhere on a leaf. The rims of striped leaves are the brightest thing in the
        picture: drawn small, the stripes become one green, and only bright rings would remain."""
        even = copy.copy(self); color, mask = self.premultiplied[..., :3], self.premultiplied[..., 3]
        around = np.dstack([blur(color[..., i], wide) for i in range(3)]) / np.maximum(blur(mask, wide), 1e-2)[..., None]
        rim = np.clip(2 - 2 * blur(mask, 14), 0, 1)[..., None]
        color = color * (color.sum((0, 1)) / mask.sum() / np.maximum(around, 1e-3)) ** 0.9 * (1 - 0.4 * rim)
        even.premultiplied = np.dstack([color, mask]).astype(np.float32)
        even.shrink()
        return even

    def leaf(self, foot, tip, width, length, bend=0.0):
        """Cuts out what lies along foot -> tip (0 to 1) and `width` across, and stands it up `length` pixels high."""
        size = self.premultiplied.shape[0]
        foot, tip = np.array(foot) * size, np.array(tip) * size
        way = tip - foot; span = np.hypot(*way); way = way / span; side = np.array([-way[1], way[0]])
        high = max(2, int(length)); wide = max(2, int(length * width * size / span))
        # From the picture that is made back to the photograph
        ys, xs = np.mgrid[0:high, 0:wide].astype(np.float32)
        along = 1 - (ys + 0.5) / high; across = ((xs + 0.5) / wide - 0.5) * width * size
        at = foot + (along * span)[..., None] * way + (-across)[..., None] * -side
        level = min(int(max(np.log2(span / high), 0)), len(self.levels) - 1)
        leaf = sample(self.levels[level], at / 2 ** level)
        # Only the leaf itself, without the tips of its neighbours
        numbers = self.parts[tuple(np.clip((at[..., ::-1] * self.parts.shape[0] / size).astype(int), 0, self.parts.shape[0] - 1).transpose(2, 0, 1))]
        count = np.bincount(numbers.ravel()); count[0] = 0
        return leaf * (numbers == count.argmax())[..., None]

def sample(plane, at):
    size = plane.shape[0]
    x, y = np.clip(at[..., 0] - 0.5, 0, size - 1.001), np.clip(at[..., 1] - 0.5, 0, size - 1.001)
    x0, y0 = x.astype(int), y.astype(int); fx, fy = (x - x0)[..., None], (y - y0)[..., None]
    return ((plane[y0, x0] * (1 - fx) + plane[y0, x0 + 1] * fx) * (1 - fy) + (plane[y0 + 1, x0] * (1 - fx) + plane[y0 + 1, x0 + 1] * fx) * fy).astype(np.float32)

def blur(plane, radius):
    """Two boxes one after the other, nearly a bell."""
    size = max(1, int(radius))
    for axis in (0, 1, 0, 1):
        padded = np.concatenate([np.zeros_like(np.take(plane, [0] * (size + 1), axis)), plane, np.zeros_like(np.take(plane, [0] * size, axis))], axis)
        total = np.cumsum(padded, axis, dtype=np.float64); n = plane.shape[axis]
        plane = ((np.take(total, range(2 * size + 1, 2 * size + 1 + n), axis) - np.take(total, range(0, n), axis)) / (2 * size + 1)).astype(np.float32)
    return plane

def parts(mask):
    """The number of the leaf that every pixel belongs to, on 512 x 512 pixels, one pixel beyond its edge. 0 is nothing."""
    small = np.asarray(Image.fromarray((mask * 255).astype(np.uint8)).resize((512, 512), Image.BOX)) > 100
    label = np.zeros((514, 514), int); solid = np.pad(small, 1); number = 0
    for start in zip(*np.nonzero(solid)):
        if label[start]: continue
        number += 1; label[start] = number; stack = [start]
        while stack:
            y, x = stack.pop()
            for near in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1), (y - 1, x - 1), (y - 1, x + 1), (y + 1, x - 1), (y + 1, x + 1)):
                if solid[near] and not label[near]: label[near] = number; stack.append(near)
    for _ in range(2):
        for shift, axis in ((1, 0), (-1, 0), (1, 1), (-1, 1)):
            moved = np.roll(label, shift, axis); label = np.where(label == 0, moved, label)
    return label[1:-1, 1:-1]

ROOM = 1.5                     # leaves may reach beyond the picture while it is made; `finish` makes everything fit

class Card:
    """One picture of the atlas, on which leaves are laid."""
    def __init__(self):
        self.side = PICTURE * SUPER
        self.whole = int(self.side * ROOM); self.off = (self.whole - self.side) // 2
        self.texels = np.zeros((self.whole, self.whole, 4), np.float32)

    def lay(self, leaf, foot, angle, shade=1.0, tint=(1, 1, 1), curve=0.0, depth=0.45, reach=0.018):
        """`foot`: where its stalk is (0 to 1). `angle`: 0 stands upright, positive leans to the right, in radians. `curve`: it bends as it goes up."""
        side = self.side; high, wide = leaf.shape[:2]
        foot = np.array(foot) * side + self.off
        box = int(np.hypot(high, wide) * (1.15 + abs(curve))) + 4
        # Only the side to which the leaf goes
        ends = np.array([foot, foot + np.array([np.sin(angle), -np.cos(angle)]) * high * 1.2, foot + np.array([np.sin(angle) + curve * np.cos(angle), -np.cos(angle) + curve * np.sin(angle)]) * high * 1.3])
        margin = wide * 0.75 + 0.05 * side
        (x0, y0), (x1, y1) = np.maximum((ends.min(0) - margin).astype(int), 0), np.minimum((ends.max(0) + margin).astype(int), self.whole)
        if x0 >= x1 or y0 >= y1: return
        ys, xs = np.mgrid[y0:y1, x0:x1].astype(np.float32)
        dx, dy = xs + 0.5 - foot[0], ys + 0.5 - foot[1]
        up = dx * np.sin(angle) - dy * np.cos(angle); right = dx * np.cos(angle) + dy * np.sin(angle)
        # Bent like a branch that hangs over
        share = np.clip(up / high, 0, 1.2); right = right - curve * high * share * share; up = up * (1 + 0.55 * curve * curve * share)
        u, v = right / wide + 0.5, 1 - up / high
        inside = (u > 0) & (u < 1) & (v > 0) & (v < 1)
        at = np.stack([np.clip(u, 0, 1) * wide, np.clip(v, 0, 1) * high], -1)
        cut = np.dstack([sample2(leaf[..., i], at) for i in range(4)]) * inside[..., None]
        cut[..., :3] *= shade * np.array(tint, np.float32)
        patch = self.texels[y0:y1, x0:x1]
        # A soft shadow on the leaves below
        if depth:
            soft = Image.fromarray((cut[..., 3] * 255).clip(0, 255).astype(np.uint8)).filter(ImageFilter.BoxBlur(reach * side))
            moved = np.roll(np.asarray(soft, np.float32) / 255, int(0.6 * reach * side), 0)
            patch[..., :3] *= (1 - depth * np.clip(moved * 1.3, 0, 1))[..., None]
        patch[:] = cut + patch * (1 - cut[..., 3:4])

    def stem(self, start, end, thick, color, bend=0.0):
        """A thin branch between two places."""
        side = self.side; start, end = np.array(start) * side + self.off, np.array(end) * side + self.off
        steps = 24; points = [start + (end - start) * (i / steps) + np.array([-(end - start)[1], (end - start)[0]]) * bend * 4 * (i / steps) * (1 - i / steps) for i in range(steps + 1)]
        lo = np.min(points, 0) - 8 - thick * side; hi = np.max(points, 0) + 8 + thick * side
        x0, y0 = np.maximum(lo.astype(int), 0); x1, y1 = np.minimum(hi.astype(int), self.whole)
        if x0 >= x1 or y0 >= y1: return
        ys, xs = np.mgrid[y0:y1, x0:x1].astype(np.float32)
        best = np.full(xs.shape, 1e9, np.float32); shade = np.zeros(xs.shape, np.float32)
        for a, b in zip(points, points[1:]):
            way = b - a; t = np.clip(((xs - a[0]) * way[0] + (ys - a[1]) * way[1]) / max(way @ way, 1e-6), 0, 1)
            dx, dy = xs - a[0] - t * way[0], ys - a[1] - t * way[1]; d = np.hypot(dx, dy)
            near = d < best; best = np.where(near, d, best); shade = np.where(near, -dy + 0.4 * dx, shade)
        radius = thick * side
        cover = np.clip(radius - best + 0.5, 0, 1)
        light = 0.75 + 0.45 * np.clip(shade / max(radius, 1), -1, 1)
        cut = np.dstack([np.full(xs.shape, c, np.float32) * light * cover for c in color] + [cover])
        patch = self.texels[y0:y1, x0:x1]; patch[:] = cut + patch * (1 - cover[..., None])

    def finish(self, stands):
        """Makes it fit, around its foot or its middle, and small."""
        pivot = np.array([0.5, 1 - BORDER if stands else 0.5]) * self.side + self.off
        ys, xs = np.nonzero(self.texels[..., 3] > 0.3)
        reach = max(np.abs(xs - pivot[0]).max(), 0 if stands else np.abs(ys - pivot[1]).max()) / (0.492 * self.side)
        if stands: reach = max(reach, (pivot[1] - ys.min()) / ((1 - BORDER - 0.012) * self.side))
        size = PICTURE * SUPER; ys, xs = np.mgrid[0:size, 0:size].astype(np.float32) + 0.5
        at = np.stack([(xs - 0.5 * size) * reach + pivot[0], (ys - (pivot[1] - self.off)) * reach + pivot[1]], -1)
        texels = sample(self.texels, at)
        if stands: texels[int((1 - BORDER) * size) + 1:] = 0
        print(f'   fits at {1 / reach:.2f}', end=' ')
        return texels.reshape(PICTURE, SUPER, PICTURE, SUPER, 4).mean((1, 3))

def sample2(plane, at):
    high, wide = plane.shape
    x, y = np.clip(at[..., 0] - 0.5, 0, wide - 1.001), np.clip(at[..., 1] - 0.5, 0, high - 1.001)
    x0, y0 = x.astype(int), y.astype(int); x1, y1 = np.minimum(x0 + 1, wide - 1), np.minimum(y0 + 1, high - 1); fx, fy = x - x0, y - y0
    return (plane[y0, x0] * (1 - fx) + plane[y0, x1] * fx) * (1 - fy) + (plane[y1, x0] * (1 - fx) + plane[y1, x1] * fx) * fy

# ---------------------------------------------------------------------------------------------------------------------- plants

GREEN = np.array([0.170, 0.234, 0.094], np.float32)
WOOD = np.array([0.10, 0.075, 0.045], np.float32)

class Leaves:
    """The leaves that are used, stalk below and tip above: (foot, tip, width) in the photograph."""
    def __init__(self):
        self.atlas = {
            'fern': Atlas('fern_02'), 'anthurium': Atlas('anthurium_botany_01'), 'calathea': Atlas('calathea_orbifolia_01'),
            'dock': Atlas('weed_plant_02'), 'pachira': Atlas('pachira_aquatica_01', 'leaves_diff', 'leaves_alpha'),
            'jacaranda': Atlas('jacaranda_tree', 'leaves_diff', 'leaves_alpha'), 'island': Atlas('island_tree_01', 'leaves_diff', 'leaves_alpha'),
            'shrub': Atlas('shrub_01'), 'sorrel': Atlas('shrub_sorrel_01'),
        }
        # Photographs were taken in different light: all greens get the same mean brightness.
        for name, atlas in self.atlas.items():
            p = atlas.premultiplied; mean = p[..., :3].sum((0, 1)) / p[..., 3].sum()
            gain = 0.21 / luminance(mean)
            atlas.premultiplied[..., :3] *= gain
            atlas.shrink()
        self.atlas['striped'] = self.atlas['calathea'].evened()
        self.cuts = {
            'fern': [((.408, .765), (.372, .024), .15), ((.604, .497), (.600, .024), .125), ((.795, .895), (.780, .108), .13), ((.170, .950), (.185, .108), .15), ((.578, .960), (.570, .505), .125)],
            'anthurium': [((.482, .163), (.988, .127), .215), ((.034, .080), (.455, .148), .19), ((.606, .294), (.985, .362), .17), ((.220, .336), (.645, .420), .19), ((.916, .952), (.837, .418), .20), ((.690, .543), (.016, .636), .25), ((.046, .886), (.716, .884), .26)],
            'calathea': [((.242, .458), (.200, .018), .39), ((.690, .432), (.646, .012), .43), ((.242, .946), (.194, .524), .39), ((.686, .922), (.652, .518), .42)],
            'dock': [((.690, .144), (.238, .120), .29), ((.664, .604), (.140, .692), .30), ((.902, .852), (.340, .932), .24)],
            'yellow': [((.138, .122), (.138, .574), .24)],
            'pachira': [((.310, .545), (.262, .032), .48), ((.690, .472), (.690, .036), .43), ((.310, .985), (.262, .452), .49), ((.710, .905), (.710, .455), .42)],
            'jacaranda': [((.160, .235), (.985, .262), .47), ((1.0, .806), (.238, .840), .43), ((.015, .505), (.422, .530), .36)],
            'island': [((.094, .400), (.086, .018), .135), ((.274, .390), (.274, .018), .18), ((.415, .362), (.420, .028), .13), ((.592, .362), (.584, .036), .14), ((.754, .412), (.714, .016), .13), ((.318, .985), (.274, .576), .145), ((.494, .990), (.506, .602), .145), ((.090, .972), (.090, .626), .17)],
            'shrub': [((.588, .356), (.574, .006), .26), ((.354, .782), (.338, .410), .28), ((.822, .716), (.862, .392), .23)],
            'sorrel': [((.204, .368), (.204, .012), .40), ((.660, .392), (.660, .010), .43), ((.226, .806), (.226, .422), .42)],
            'blade': [((.907, .585), (.910, .020), .030), ((.962, .680), (.959, .070), .060), ((.350, .967), (.970, .969), .036)],
            'frond': [((.408, .765), (.372, .024), .15), ((.795, .895), (.780, .108), .13), ((.170, .950), (.185, .108), .15)],
        }

    def cut(self, kind, index, length, narrow=1.0):
        name = {'yellow': 'dock', 'calathea': 'striped', 'blade': 'calathea', 'frond': 'fern'}.get(kind, kind)
        cuts = self.cuts[kind]; foot, tip, width = cuts[index % len(cuts)]
        leaf = self.atlas[name].leaf(foot, tip, width, length * PICTURE * SUPER)
        own = luminance(leaf[..., :3]).sum() / max(leaf[..., 3].sum(), 1); leaf[..., :3] *= (0.21 / max(own, 0.02)) ** 0.7
        if narrow != 1.0:
            wide = max(2, int(leaf.shape[1] * narrow))
            leaf = np.dstack([np.asarray(Image.fromarray(leaf[..., i]).resize((wide, leaf.shape[0]), Image.LANCZOS)) for i in range(4)]).clip(0, None)
        return leaf

def warm(rng, amount=0.12):
    """Some leaves are yellower, others bluer."""
    way = rng.uniform(-1, 1) * amount
    return (1 + way, 1, 1 - 1.4 * way)

FOOT = np.array([0.5, 1 - BORDER])

def shoot(leaves, rng, kind, length, narrow=1.0, gap=0.038, spread=0.85, sides=10, tall=0.82, wide=0.52, tips=(0.0, -0.55, 0.55)):
    """The end of a branch, which grows from the lower edge: a stem with smaller ones at both sides, and leaves on all of them. Some hang
    in the dark behind, others reach into the light: that is what remains of the leaves when the picture becomes small."""
    card = Card(); lean = rng.uniform(-0.08, 0.08); way = np.array([np.sin(lean), -np.cos(lean)])
    ways = [(1.0, FOOT, lean, tall, 0.0065, 0.30)]
    for k in range(sides):
        share = 0.12 + 0.74 * (k + rng.uniform(-0.3, 0.3)) / (sides - 1); side = k % 2 * 2 - 1
        far = wide * (1.05 - 0.72 * share) * rng.uniform(0.62, 1.10)
        ways.append(([0.42, 1.25, 1.10, 0.45, 0.70, 1.20, 0.50, 0.80, 1.25, 0.60][k % 10] * rng.uniform(0.9, 1.1), FOOT + way * tall * share, lean + side * rng.uniform(0.70, 1.15), far, 0.0045, 0.12))
    for light, start, angle, far, thick, bare in sorted(ways, key=lambda entry: entry[0]):
        along = np.array([np.sin(angle), -np.cos(angle)]); bend = rng.uniform(-0.06, 0.06)
        card.stem(start, start + along * far, thick, WOOD * 1.4 * light, bend=0)
        count = max(2, int(far * (1 - bare) / gap)); turn = rng.integers(0, 2) * 2 - 1
        for k in range(count):
            share = bare + (1 - bare) * (k + 0.5) / count; turn = -turn
            leaf = leaves.cut(kind, int(rng.integers(0, 99)), length * rng.uniform(0.78, 1.12), narrow * rng.uniform(0.88, 1.08))
            card.lay(leaf, start + along * far * share, angle + turn * spread * rng.uniform(0.75, 1.25) * (1.15 - 0.45 * share), shade=light * rng.uniform(0.70, 1.22), tint=warm(rng), curve=rng.uniform(-0.18, 0.18), depth=0.60, reach=0.012)
        for turn in tips:
            leaf = leaves.cut(kind, int(rng.integers(0, 99)), length * rng.uniform(0.80, 1.05), narrow * rng.uniform(0.88, 1.08))
            card.lay(leaf, start + along * far, angle + turn + rng.uniform(-0.15, 0.15), shade=light * rng.uniform(0.95, 1.30), tint=warm(rng), curve=rng.uniform(-0.12, 0.12), depth=0.60, reach=0.012)
    return card.finish(True)

def fan(card, leaves, rng, kind, fronds, narrow=1.0):
    """Leaves that rise from one foot and hang over. `fronds`: (lean, length, curve)."""
    for lean, length, curve in sorted(fronds, key=lambda frond: -abs(frond[0])):
        leaf = leaves.cut(kind, int(rng.integers(0, 99)), length, narrow)
        card.lay(leaf, FOOT + np.array([0.02 * np.sin(lean * 3), 0.0]), lean, shade=rng.uniform(0.82, 1.15), tint=warm(rng, 0.09), curve=curve, depth=0.5)

def fern(leaves, rng, count=21, tall=0.90):
    card = Card(); fronds = []
    for i in range(count):
        side = (i / (count - 1) - 0.5) * 2
        fronds.append((side * 0.95 + rng.uniform(-0.06, 0.06), tall * (1.0 - 0.42 * abs(side) ** 0.8) * rng.uniform(0.80, 1.02), 0.24 * side + rng.uniform(-0.06, 0.06)))
    fan(card, leaves, rng, 'frond', fronds, narrow=1.15)
    return card.finish(True)

def bracken(leaves, rng):
    card = Card()
    fan(card, leaves, rng, 'jacaranda', [(-0.95, 0.60, -0.24), (0.95, 0.60, 0.24), (-0.55, 0.74, -0.16), (0.52, 0.76, 0.18), (-0.18, 0.86, -0.08), (0.20, 0.84, 0.10)], narrow=0.92)
    return card.finish(True)

def stalked(leaves, rng, kind, count, size, spread, low=0.35, high=0.62, narrow=1.0):
    """Large leaves on stalks of different length."""
    card = Card(); stalks = []
    for i in range(count):
        side = ((i * 0.618 + 0.3) % 1 - 0.5) * 2
        lean = side * spread; rise = rng.uniform(low, high) * (1 - 0.25 * abs(side))
        top = FOOT + np.array([np.sin(lean), -np.cos(lean)]) * rise
        stalks.append((rise, top, lean, side))
    for rise, top, lean, side in sorted(stalks, key=lambda stalk: -stalk[0]):
        card.stem(FOOT, top, 0.0050, GREEN * 0.75, bend=0.06 * side)
        leaf = leaves.cut(kind, int(rng.integers(0, 99)), size * rng.uniform(0.85, 1.12), narrow)
        card.lay(leaf, top, lean * 1.5 + rng.uniform(-0.25, 0.25), shade=rng.uniform(0.80, 1.16), tint=warm(rng, 0.08), curve=0.16 * side, depth=0.5)
    return card.finish(True)

def rosette(leaves, rng, kind, count, length, narrow=1.0, wide=1.15):
    card = Card(); fronds = []
    for i in range(count):
        side = (i / (count - 1) - 0.5) * 2
        fronds.append((side * wide + rng.uniform(-0.08, 0.08), min(length * rng.uniform(0.85, 1.05), 0.47 / max(abs(np.sin(side * wide * 1.12)), 0.01)), 0.18 * side))
    fan(card, leaves, rng, kind, fronds, narrow)
    return card.finish(True)

def herb(leaves, rng, kind, stems, pairs, size, tall):
    """Upright stems with pairs of leaves, larger ones below."""
    card = Card()
    for s in range(stems):
        lean = (s - (stems - 1) / 2) * 0.24 + rng.uniform(-0.06, 0.06); high = tall * rng.uniform(0.78, 1.0)
        way = np.array([np.sin(lean), -np.cos(lean)]); foot = FOOT + np.array([0.05 * (s - (stems - 1) / 2), 0])
        card.stem(foot, foot + way * high, 0.0055, GREEN * np.array([0.9, 0.7, 0.8]), bend=0.03)
        for p in range(pairs):
            share = 0.22 + 0.78 * p / (pairs - 1); large = size * (1.15 - 0.70 * share)
            for side in (-1, 1):
                leaf = leaves.cut(kind, int(rng.integers(0, 99)), large * rng.uniform(0.85, 1.1))
                card.lay(leaf, foot + way * high * share, lean + side * rng.uniform(0.85, 1.35) * (1.15 - 0.55 * share), shade=rng.uniform(0.80, 1.18) * (0.78 + 0.3 * share), tint=warm(rng, 0.08), curve=0.14 * side, depth=0.4)
    return card.finish(True)

def seedling(leaves, rng):
    """Young trees with leaves like hands."""
    card = Card()
    for lean, high, size in [(-0.42, 0.42, 0.34), (0.45, 0.46, 0.34), (-0.12, 0.60, 0.40), (0.16, 0.34, 0.30), (-0.62, 0.26, 0.28), (0.66, 0.28, 0.28)]:
        top = FOOT + np.array([np.sin(lean), -np.cos(lean)]) * high
        card.stem(FOOT, top, 0.0050, WOOD * 1.7, bend=0.05 * np.sign(lean))
        leaf = leaves.cut('pachira', int(rng.integers(0, 99)), size)
        card.lay(leaf, top + np.array([0, 0.30 * size]), lean * 0.9, shade=rng.uniform(0.85, 1.15), tint=warm(rng, 0.07), depth=0.5)
    return card.finish(True)

def carpet(leaves, rng):
    """A low cushion of clover."""
    card = Card(); places = []
    for i in range(80):
        x = rng.uniform(0.08, 0.92); y = rng.uniform(0.10, 0.36) * (1 - 1.3 * (x - 0.5) ** 2)
        places.append((y, x))
    for high, x in sorted(places, reverse=True):
        size = rng.uniform(0.10, 0.17); top = np.array([x, FOOT[1] - high])
        card.stem((0.5 + 0.75 * (x - 0.5), FOOT[1]), top, 0.0028, GREEN * 0.8)
        leaf = leaves.cut('sorrel', int(rng.integers(0, 99)), size)
        flat = np.dstack([np.asarray(Image.fromarray(leaf[..., i]).resize((leaf.shape[1], int(leaf.shape[0] * 0.62)))) for i in range(4)])
        card.lay(flat, top + np.array([0, 0.3 * size]), rng.uniform(-0.4, 0.4), shade=rng.uniform(0.75, 1.2), tint=warm(rng, 0.10), depth=0.35)
    return card.finish(True)

def grass(leaves, rng, blades=120, tall=0.92, wide=1.15, kinds=3):
    card = Card(); laid = []
    for i in range(blades):
        x = 0.5 + 0.24 * np.sin(i * 2.4) * rng.uniform(0.2, 1.0)
        laid.append((x, (x - 0.5) * 1.0 + rng.uniform(-0.20, 0.20), rng.uniform(0.40, 1.0) * tall))
    for x, lean, high in sorted(laid, key=lambda blade: -blade[2]):
        stalk = leaves.cut('blade', int(rng.integers(0, kinds)), high)
        rows = stalk.shape[0]; cols = max(6, int(0.030 * wide * rng.uniform(0.7, 1.2) * PICTURE * SUPER))
        color = np.dstack([np.asarray(Image.fromarray(stalk[..., i]).resize((cols, rows), Image.BILINEAR)) for i in range(4)])
        color = color[..., :3] / np.maximum(color[..., 3:4], 0.4)
        # A blade is folded in the middle and runs to a point.
        up = 1 - (np.arange(rows) + 0.5) / rows; across = ((np.arange(cols) + 0.5) / cols - 0.5) * 2
        half = np.clip(1.05 - up ** 2.2, 0.0, 1) * (0.72 + 0.28 * np.clip(up * 5, 0, 1))
        mask = np.clip((half[:, None] - np.abs(across)[None, :]) * cols / 2 + 0.5, 0, 1)
        fold = np.where(across < 0, 0.80, 1.14)[None, :] * (1 + 0.35 * np.exp(-(across * 7) ** 2))[None, :]
        color = color * (fold * (0.45 + 0.75 * up[:, None]))[..., None]
        card.lay(np.dstack([color * mask[..., None], mask]), (x, FOOT[1]), lean, shade=rng.uniform(0.70, 1.15), tint=warm(rng, 0.20), curve=np.sign(lean) * rng.uniform(0.0, 0.30), depth=0.22, reach=0.006)
    return card.finish(True)

def coverage(card):
    return float((card[..., 3] > 0.5).mean())

def plants():
    leaves = Leaves(); rng = lambda salt: np.random.default_rng(salt)
    # Leaves on trees are small: a card is a branch of about a metre.
    cards = [
        ('ramo di ficus', lambda: shoot(leaves, rng(1), 'anthurium', 0.17, 1.15)), ('felce', lambda: fern(leaves, rng(6))),
        ('foglie larghe', lambda: stalked(leaves, rng(7), 'calathea', 12, 0.36, 0.78, 0.18, 0.56)), ('erba', lambda: grass(leaves, rng(8))),
        ('ramo tondo', lambda: shoot(leaves, rng(2), 'island', 0.155, 1.30, gap=0.040)),
        ('ramo a piuma', lambda: shoot(leaves, rng(3), 'jacaranda', 0.34, 1.05, gap=0.095, sides=8, tips=(0.0,))),
        ('ramo lungo', lambda: shoot(leaves, rng(4), 'anthurium', 0.21, 0.58, gap=0.028, spread=0.60, sides=11)),
        ('ramo a mani', lambda: shoot(leaves, rng(5), 'pachira', 0.23, 1.05, gap=0.070, sides=9, tips=(0.0,))),
        ('felcione', lambda: bracken(leaves, rng(9))), ('rosetta', lambda: rosette(leaves, rng(10), 'anthurium', 13, 0.84, 0.80, 1.25)),
        ('romice', lambda: stalked(leaves, rng(11), 'dock', 9, 0.50, 0.85, 0.08, 0.30, 0.95)), ('ortica', lambda: herb(leaves, rng(12), 'shrub', 4, 7, 0.24, 0.86)),
        ('alberello', lambda: seedling(leaves, rng(13))), ('trifoglio', lambda: carpet(leaves, rng(14))),
        ('canne', lambda: grass(leaves, rng(15), 60, 0.94, 2.1)), ('pianta alta', lambda: stalked(leaves, rng(16), 'anthurium', 16, 0.46, 0.62, 0.12, 0.56, 0.95)),
    ]
    rows = []
    for name, make in cards:
        card = make(); weight = card[..., 3]; mean = card[..., :3].sum((0, 1)) / weight.sum()
        hue = (GREEN / luminance(GREEN)) / (mean / luminance(mean))
        card[..., :3] *= luminance(GREEN) / luminance(mean) * hue ** 0.35
        # The border below stays free.
        print(f'{name}: covers {coverage(card):.2f}, colour {np.round(mean, 3)}')
        rows.append(card)
    grid = np.concatenate([np.concatenate(rows[i:i + 4], 1) for i in range(0, len(rows), 4)], 0)
    save('plants', spread(grid), grid[..., 3], 90)

def spread(texels):
    """Colours of the leaves, continued into the holes around them, so that smaller versions do not get dark edges."""
    color, weight = texels[..., :3].copy(), texels[..., 3].copy(); levels = [(color, weight)]
    while min(levels[-1][1].shape) > 1:
        c, w = levels[-1]; h, v = w.shape
        levels.append((c.reshape(h // 2, 2, v // 2, 2, 3).sum((1, 3)), w.reshape(h // 2, 2, v // 2, 2).sum((1, 3))))
    filled = levels[-1][0] / np.maximum(levels[-1][1], 1e-6)[..., None]
    for c, w in reversed(levels[:-1]):
        up = filled.repeat(2, 0).repeat(2, 1); own = c / np.maximum(w, 1e-6)[..., None]; share = np.clip(w * 4, 0, 1)[..., None]
        filled = own * share + up * (1 - share)
    return filled

def save(name, color, below, quality):
    top = (encoded(color) * 255 + 0.5).astype(np.uint8)
    low = np.repeat((np.clip(below, 0, 1) * 255 + 0.5).astype(np.uint8)[..., None], 3, 2)
    path = f'{OUT}/{name}.jpg'
    Image.fromarray(np.concatenate([top, low], 0)).save(path, quality=quality, subsampling=2, optimize=True)
    print(path, top.shape, os.path.getsize(path) // 1024, 'kB')

# -------------------------------------------------------------------------------------------------------------------- surfaces

def surface(name, asset, mean, hue=0.5, size='1k', diffuse='Diffuse', height='Displacement', contrast=1.0, quality=88, squeeze=(1, 99), hills=0.35):
    color = linear(source(f'{asset}.{diffuse}.{size}.jpg').convert('RGB')); mean = np.array(mean, np.float32)
    own = color.mean((0, 1)); gain = luminance(mean) / luminance(own) * ((mean / luminance(mean)) / (own / luminance(own))) ** hue
    color = color * gain
    if contrast != 1.0:
        light = luminance(color)[..., None]; middle = light.mean(); color = color * (np.maximum(light, 1e-4) / middle) ** (contrast - 1)
    relief = np.asarray(source(f'{asset}.{height}.{size}.jpg').convert('F'), np.float32)
    # The ground has its own hills: only half of the wide ones stay, the small ones become clear.
    wide = 1024 // 14; around = blur(np.pad(relief, 2 * wide, 'wrap'), wide)[2 * wide:-2 * wide, 2 * wide:-2 * wide]
    relief = relief - (1 - hills) * around
    low, high = np.percentile(relief, squeeze); relief = np.clip((relief - low) / max(high - low, 1), 0, 1)
    print(name, 'mean', np.round(color.mean((0, 1)), 3), 'height', round(float(relief.mean()), 2))
    save(name, color, relief, quality)

def moss():
    """Moss in grey, without the leaves and twigs that lie on it: cushions are cut out of the photograph and laid beside each other. Above
    its brightness, below its height. The shaders give it its colour, so one picture is enough for bark, stones and ground."""
    photo = luminance(linear(source('forest_leaves_02.Diffuse.2k.jpg').convert('RGB')))
    relief = np.asarray(source('forest_leaves_02.Displacement.2k.jpg').convert('F'), np.float32); relief = relief / relief.max()
    # Middle and radius of cushions on which nothing lies, in pixels
    cushions = [(460, 673, 84), (250, 810, 44), (400, 918, 48), (520, 925, 40), (285, 950, 42), (540, 773, 40), (335, 640, 34)]
    rng = np.random.default_rng(21); side = PICTURE
    height, light = np.zeros((side, side), np.float32), np.zeros((side, side), np.float32)
    for number in range(320):
        x, y, radius = cushions[number % len(cushions)]
        middle, turn, size = rng.uniform(0, side, 2), rng.uniform(0, 2 * np.pi), rng.uniform(0.6, 1.1)
        # The first ones leave no hole.
        if number < 144: middle, size = (np.array([number % 12, number // 12]) + rng.uniform(0.2, 0.8, 2)) * side / 12, 45 / radius
        reach = int(radius * size); across = np.arange(-reach, reach + 1); xs, ys = np.meshgrid(across, across)
        at = np.stack([(np.cos(turn) * xs - np.sin(turn) * ys) / size + x, (np.sin(turn) * xs + np.cos(turn) * ys) / size + y], -1)
        # Cushions are not round.
        angle = np.arctan2(ys, xs); edge = 1 + 0.10 * np.sin(3 * angle + number) + 0.06 * np.sin(5 * angle + 2.0 * number)
        away = np.hypot(xs, ys) / (reach * edge); dome = np.clip(1 - away ** 2.6, 0, 1)
        cut, deep = sample2(photo, at), sample2(relief, at)
        # A twig that lies in the way is no brighter than moss.
        own = np.clip(cut / max(cut[dome > 0].mean(), 1e-3), 0.2, 1.5) ** 1.5
        fine = deep - deep[dome > 0].mean()
        top = dome * rng.uniform(0.62, 0.92) + 0.35 * fine * (dome > 0) + 0.10 * (own - 1) * (dome > 0)
        rows, columns = (ys + int(middle[1])) % side, (xs + int(middle[0])) % side
        above = (top > height[rows, columns]) & (dome > 0)
        height[rows[above], columns[above]] = top[above]
        light[rows[above], columns[above]] = (own * rng.uniform(0.80, 1.20))[above]
    low, high = np.percentile(height, (2, 99.5)); height = np.clip((height - low) / (high - low), 0, 1)
    # Little light reaches the ground between the cushions.
    light = light * (0.18 + 0.92 * height ** 1.3); light = np.clip(light * 0.24 / light.mean(), 0, 1)
    print('moss mean', round(float(light.mean()), 3), 'height', round(float(height.mean()), 2))
    save('moss', np.repeat(light[..., None], 3, 2), height, 84)

if __name__ == '__main__':
    if not ONLY or 'plants' in ONLY: plants()
    if not ONLY or 'moss' in ONLY: moss()
    # Name, photograph, mean colour in linear light, and how much of the hue of that mean replaces the own one
    for args in [
        ('bark', 'bark_willow_02', (0.21, 0.17, 0.127), 0.6), ('ground', 'forest_leaves_03', (0.170, 0.124, 0.072), 0.45, '1k', 'Diffuse', 'Displacement', 0.82),
        ('stone', 'rock_face_03', (0.36, 0.37, 0.33), 0.9), ('mud', 'brown_mud_03', (0.20, 0.145, 0.095), 0.6), ('metal', 'rusty_metal_04', (0.33, 0.25, 0.20), 0.5),
        ('planks', 'weathered_brown_planks', (0.28, 0.21, 0.145), 0.5),
    ]:
        if not ONLY or args[0] in ONLY: surface(*args)
