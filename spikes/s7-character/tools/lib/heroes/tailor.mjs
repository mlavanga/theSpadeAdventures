// Dresses one hero: collects cloth, gear and weapons over a body, removes the skin below them and gives every part its paint.
import { bleed, blend, canvas, colorPicture, dab, darken, glossPicture, glowPicture, reliefPicture, sheetOfPatches, trace } from './canvas.mjs'
import { areaOf, eyesInPicture, HAIR, marksOf, paintFlesh } from './flesh.mjs'
import { facing, set, workshop } from './gear.mjs'
import { comb } from './hair.mjs'
import { add, clamp, cross, inverse, ramp, sub, turnTimes, turnUnit, unit } from './maths.mjs'
import { cloth, cut, follow, join, only, reach, stick, tidy } from './mesh.mjs'
import { eitherSide, inShade, netOver, surroundings } from './sky.mjs'
import { thin } from './thin.mjs'

const SIZE = 1024
/** Most triangles of a hero, and of the clothes that are cut from the body. */
const TRIANGLES = 19600
const CLOTH = 3800
/** So far the skin still reaches below the cloth, in metres. */
const MARGIN = 0.022

/**
 * Darkens the painted `sheet` of the gear where it is less open: a weapon (`alone`) by itself, everything else on the `figure`. A plate
 * without a thickness has one picture for both sides, so the outside counts, wherever its normal points.
 */
export function shadeGear(sheet, gear, figure) {
  const kinds = Map.groupBy(gear.f, ([a]) => gear.v[a].alone ?? (gear.v[a].isThin ? 'thin' : 'solid'))
  for (const [kind, f] of kinds) {
    const mesh = { v: gear.v, f }
    const open = kind === 'solid' ? figure : eitherSide(kind === 'thin' ? figure : surroundings([mesh]))
    darken(sheet, mesh, netOver(mesh, open), inShade)
  }
}

export function tailor({ joints, skin, eyes, brows, hair }) {
  joints = [...joints]
  const index = name => {
    const found = joints.findIndex(joint => joint.name === name)
    if (found < 0) throw new Error(`there is no joint ${name}`)
    return found
  }
  const at = name => joints[index(name)].at
  const garments = []
  const covers = []
  const kit = []
  const sheet = sheetOfPatches(SIZE)
  const shop = workshop(sheet)
  const share = (corner, ...names) => corner.w.reduce((sum, [joint, weight]) =>
    sum + (names.some(name => joints[joint].name.startsWith(name)) ? weight : 0), 0)

  const tools = {
    shop, at, share, skin, hair,
    /** A garment from the skin where every function of `region` is positive, in metres from its edge. */
    wear(region, { paint, ...cut_ }) {
      const piece = region.reduce((mesh, edge) => cut(mesh, edge), skin)
      const shell = cloth(piece, cut_)
      garments.push({ mesh: shell, paint, region })
      covers.push(corner => Math.min(...region.map(edge => edge(corner))))
      return shell
    },
    /** Skin below something built is removed as well. */
    cover: region => covers.push(corner => Math.min(...region.map(edge => edge(corner)))),
    /** Gear that is stiff and follows one joint. */
    fix(mesh, joint) {
      kit.push(stick(mesh, index(joint)))
      return mesh
    },
    /** Gear that bends with the body below. */
    drape(mesh, count) {
      kit.push(follow(mesh, skin, count))
      return mesh
    },
    /** Gear whose weights a function gives by the names of joints. */
    hang(mesh, weights) {
      for (const corner of mesh.v) corner.w = Object.entries(weights(corner)).filter(([, w]) => w > 1e-4).map(([name, w]) => [index(name), w])
      kit.push(mesh)
      return mesh
    },
    /** One more joint for the program to move: weapons, strings, tails of a coat. */
    joint(name, parent, place, world = [0, 0, 0, 1]) {
      const above = joints[index(parent)]
      joints.push({ name, parent: index(parent), at: place, world: turnUnit(world), turn: turnUnit(turnTimes(inverse(above.world), world)) })
    },
    reach,
    /** A row of joints that the program lets swing, `tail_<name>_<n>`, and the weights of cloth that hangs on them. */
    tail(name, parent, places) {
      places.slice(0, -1).forEach((place, i) => {
        const down = unit(sub(places[i + 1], place))
        tools.joint(`tail_${name}_${i}`, i === 0 ? parent : `tail_${name}_${i - 1}`, place, facing(cross(down, [1, 0, 0]), down))
      })
      const [top, bottom] = [places[0][1], places.at(-1)[1]]
      const count = places.length - 1
      return ({ p }) => {
        const t = clamp((top - p[1]) / (top - bottom)) * count
        const weights = Object.fromEntries(Array.from({ length: count }, (_, i) => [`tail_${name}_${i}`, Math.max(0, i === 0 && t < 0.5 || i === count - 1 && t > count - 0.5 ? 1 : 1 - Math.abs(t - i - 0.5))]))
        const held = ramp(0.45, 0, t)
        for (const key of Object.keys(weights)) weights[key] *= 1 - held
        return { [parent]: held, ...weights }
      }
    },
    /**
     * The weapons: `wear` gives for every part { on, at, out, up }, its place on the body while it is not in hand. On a vine both
     * weapons are worn, so their places must leave room for each other, and for the arms and the weapon that move past them.
     * `cargo test -p ts_animation worn` plays the movements and tells what goes through what.
     */
    arm(slot, { parts, arrow }, wear) {
      for (const [i, { hand, make }] of parts.entries()) {
        const side = hand === 'l' ? 1 : -1
        const grip = `grip_${hand}`
        if (!joints.some(({ name }) => name === grip)) {
          const knuckle = at(`middle_01_${hand}`)
          tools.joint(grip, `hand_${hand}`, add(knuckle, [-side * 0.012, -0.03, 0.004]), facing([side, 0, 0], [0, 0, 1]))
        }
        const { on, at: place, out, up } = wear[i]
        tools.joint(`wear_${slot}_${hand}`, on, place, facing(out, up))
        const name = `weapon_${slot}_${hand}`
        const parent = joints[index(slot === 0 ? grip : `wear_${slot}_${hand}`)]
        tools.joint(name, parent.name, parent.at, parent.world)
        const mesh = set(make(shop), parent.at, parent.world)
        // Weapons move by themselves, so they cast no dark on the figure and it casts none on them.
        for (const corner of mesh.v) corner.alone = name
        const strings = mesh.v.filter(corner => corner.string)
        stick(mesh, index(name))
        if (strings.length > 0) {
          const middle = strings.reduce((sum, { p }) => sum.map((x, axis) => x + p[axis] / strings.length), [0, 0, 0])
          tools.joint('string', name, middle, parent.world)
          for (const corner of strings) corner.w = [[index('string'), 1]]
        }
        kit.push(mesh)
        if (arrow) {
          tools.joint('arrow', name, parent.at, parent.world)
          const shaft = set(arrow(shop), parent.at, parent.world)
          for (const corner of shaft.v) corner.alone = 'arrow'
          kit.push(stick(shaft, index('arrow')))
        }
      }
    },
    /** @returns the parts for `packHero` */
    finish(pictures, look) {
      // Fewer triangles first and paint afterwards, so that every painted line stays straight.
      const { sheet: gear, place, scale } = sheet.finish()
      const gearMesh = tidy(join(kit))
      gearMesh.v.forEach(corner => { corner.t = place(corner.k, corner.t) })
      const shells = join(garments.map(({ mesh }) => mesh)).f.length
      for (const garment of garments) garment.mesh = thin(tidy(garment.mesh), Math.round(garment.mesh.f.length * Math.min(1, CLOTH / shells)))
      // The face, the brows and the eyes keep every triangle. Hands, neck and hair give up what is missing.
      // In the picture of the pack a band of the shins, always below boots and trousers, lies where the hair of the heroes is.
      const naked = only(cut(skin, corner => covers.reduce((least, cover) => Math.min(least, MARGIN - cover(corner)), 1)),
        corners => !corners.some(({ p, t }) => p[1] < at('neck_01')[1] && areaOf(t) !== 'skin'))
      const [browsInFront, ...locks] = comb([only(brows, corners => corners.some(({ n }) => n[2] > 0)), ...hair], HAIR.size).meshes
      const isFace = ({ p }) => p[1] > at('Head')[1] - 0.02 && p[2] > 0.02
      const spare = TRIANGLES - gearMesh.f.length - garments.reduce((sum, { mesh }) => sum + mesh.f.length, 0) - eyes.f.length - browsInFront.f.length
      const mane = join(locks)
      const curls = thin(tidy(mane), Math.round(mane.f.length * Math.min(1, spare / (naked.f.length + mane.f.length))))
      const bare = thin(tidy(naked), spare - curls.f.length, corner => isFace(corner) ? 1e6 : 1)
      bare.v.forEach(corner => { corner.o = corner.p })
      const eyeballs = eyesInPicture(eyes)

      // How open every place is on the dressed figure.
      const body = [bare, ...garments.map(({ mesh }) => mesh)]
      const figure = surroundings([...body, eyeballs, browsInFront, curls, only(gearMesh, ([{ alone }]) => !alone)], body)

      const weave = canvas(SIZE)
      for (const { mesh, paint, region } of garments) {
        const open = netOver(mesh, figure)
        trace(mesh, SIZE, (pixel, corners, shares, metres, index) => {
          const [x, y, z] = blend(corners, shares, 'p')
          const [p, n] = [blend(corners, shares, 'o'), blend(corners, shares, 'n')]
          const e = Math.max(0, Math.min(...region.map(edge => edge({ p, n }))))
          const light = open(index, shares)
          const painted = paint({ x, y, z, e, n })
          dab(weave, pixel, { ...painted, c: inShade(painted.c, light) }, metres)
          weave.open[pixel] = light
        })
      }
      bleed(weave)
      shadeGear(gear, gearMesh, figure)

      const flesh = paintFlesh(pictures, { skin: bare, eyes: eyeballs, brows: browsInFront, hair: curls, open: mesh => netOver(mesh, figure) }, look, marksOf(eyes, at))
      const head = join(flesh.meshes)
      const material = {}
      return {
        joints, scale,
        parts: [
          { name: 'flesh', mesh: tidy(head), material, pictures: { color: colorPicture(flesh.sheet), relief: reliefPicture(flesh.sheet, flesh.relief), gloss: glossPicture(flesh.sheet) } },
          { name: 'cloth', mesh: tidy(join(garments.map(({ mesh }) => mesh))), material, pictures: { color: colorPicture(weave), relief: reliefPicture(weave), gloss: glossPicture(weave) } },
          { name: 'kit', mesh: gearMesh, material, pictures: { color: colorPicture(gear), relief: reliefPicture(gear), gloss: glossPicture(gear), glow: glowPicture(gear) } },
        ],
      }
    },
  }
  return tools
}
