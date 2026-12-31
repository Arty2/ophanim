# Models, movement and actions in files

Asked for on 2026-12-30: a thing's shape, how it moves and what it does should be apart, so that each can be refined without breaking
the others, and so that people can be moved by motion capture from OptiTrack one day.

**In short: yes.** The shape, the bones and the clips go in one standard file, GLB. What it does is one word in the small text file
that Ophanim already reads beside a stencil. What needs thinking stays in code, and is only named there.

Steps 1, 3 and 4 are built: GLB files are read, and the fan, the furniture and all else with a set shape are such files; and people are moved through one pose of bones. Of step 5, people are
GLB files whose bones bend them, on every side; walking and running as clips isn't built.

## Before

- 33 kinds of things were made by code (`core/furniture.rs`, `beast.rs`, `figure.rs`), and what each is for is in
  `Model::role` in `core/model.rs`. A finer chair meant writing Rust.
- People are already half of the way there. `Body` in `core/body.rs` decides what they do, makes a `Pose` of angles, and `rig.rs`
  bends the body by it. The seam was there, but the pose had no twist, no bend in the back and no wrists, so it couldn't hold what a
  real person does.

## Three layers

| | Where | Who changes it |
|---|---|---|
| **Shape and bones** | `chair.glb`: sides, lines, nodes, a skin | Whoever models |
| **Movement** | Clips in a GLB: a lift going up, a walk. Those of people are in a file of their own, `people.glb`, on the same bones | Whoever animates |
| **What it does** | One word in `chair.toml` | Whoever adds the thing |
| **How that's done** | Rust: physics, sitting down, reaching for a door, Seraphim | Code |

They only meet by **names**: of nodes, bones and clips. A test loads each file and fails if a name that's needed is gone, so
a new shape can't quietly break a movement.

**Why GLB**: an open standard, one file, with nodes, skins, clips and shapes that become others. Blender and most programs write it.
FBX has these too, but is closed and comes in many versions. USD is much larger. OBJ has no bones.

## The text file

It's the `.toml` that a stencil can have already (`core/about.rs`), with more words for `play`. No second format.

```toml
words = ["armchair"]
floor = true
play = "sit"
```

- `play` takes what's in `Use` and `Motion` in `core/drawing.rs`: `sit`, `lie`, `drive`, `ride`, `lift`, `open`, `push`, `blow`,
  beside `falls`, `stand` and the rest of today.
- **Where** isn't in it but in the model, as an empty node that moves along with the shape: `seat`, `top`, `hinge`,
  `handlebar`. So there are no numbers to keep in step by hand.
- **How far** isn't either: it's the clip's. The blades of the fan turn as its clip says.
- Without a file, or with a word that isn't known, it's a solid thing to stand on, as now. Debug says why.
- Things of Ophanim's own need none while they still have a `Kind` in code, or the same would be said twice. The fan has none.

**Left out on purpose**: conditions, scripts, formulas, speeds, paths and addresses. If a thing needs those, that's a new word in Rust.

## Safety

- Only `.glb`, never `.gltf`, which names other files. One that points outside itself is refused.
- Read in the helper process, with the limits on size and sides that OBJ and FBX have, and handed over in Ophanim's own format.
- No new crate: the reader is `core/form/glb.rs`. Packed files (Draco, meshopt) are refused, as unpacking them is much code.
- A text file can only choose among words. It's at most 64 KB, and nothing in it is run or opened.
- Files in `assets/models` are built into the exe, so no one can swap them on disk.

## Exceptions

**Monitors.** The shape, the trolley and the lift can be a GLB. `play = "screen"` with a node `glass` says only that Seraphim can
show something there. Joining, the PIN, nicknames, portrait and Identify stay in code, and no address or key ever goes in a file.

**Those that become another** (Metamorphose):

| | How |
|---|---|
| People and children | The owner's choice: the 3D body on every side, so the drawn front goes away. One body with shapes to blend (glTF's morph targets) in place of the numbers in `build.rs`. They must share their corners, or nobody can grow into someone else in half a second. Someone's own model, with other corners, swaps at once |
| Trees and plants | No two are the same: they're grown by code from a number. They stay in code |
| Monitors | One file with both screens as nodes, so that there's one trolley. Portrait is the same screen, turned |
| Made to measure (tables, walls, shelves) | Files, too: code stretched them just the same. A movable wall is three files, by how many of its ends are open |

**Cats and dogs** have bones in code (`beast.rs`), of another kind than people's. After people, if at all.

## People, and motion capture

One pose for everyone, `Bones` in `core/bones.rs`: the turn of 17 bones, each from the one it hangs on. Where the hips are comes with
clips, as today it's worked out from the feet. The names are those of the
[VRM](https://github.com/vrm-c/vrm-specification) standard (`hips`, `spine`, `leftUpperArm` …), which is GLB with agreed names, and so is how they stand at rest. VRM's shoulders,
toes and fingers are left out: the body raises its shoulders itself with the arms, and the others aren't drawn.

```
a clip, by what they do ─┐
today's code ────────────┼─→ pose of 17 bones ─→ hands and feet put right ─→ body
OptiTrack, live ─────────┘
```

- Only **turns** go from one person to another, and the height of the hips by the length of the legs. So a tall performer can move a child.
- What depends on the room stays in code, after the clip: hands on a handlebar, feet on a slope, sitting on a seat of any height,
  looking at someone, trembling.
- A walk also says how far it goes, or feet slide: from how far its hips move in the clip.
- **Recorded first.** Motive saves FBX and BVH, and Blender turns either into a clip. That needs nothing from Ophanim but the steps
  below, and tries everything but the network.
- **Live after that.** Motive sends its skeletons over the local network (NatNet, UDP). What each message holds, whether the format may
  be read without OptiTrack's own library, and Motive's bone names must be checked against their documents and a real recording.
- It's for performers before an audience (the owner, 2026-12-30). AGENTS.md allows network traffic only for the updater and Seraphim, so
  that rule gets its exception in step 7: off until it's turned on, only from the PC that's named, and recorded and replayed in tests as
  the Wii Remote is.
- Who's captured has no physics pulling at them: they go where the performer goes, and others are pushed by them. Calibration already
  has the wall in millimetres, so the stage only needs lining up with it once.

## Steps

Each is of use by itself, and Ophanim works after each.

1. **GLB, and the fan.** Built. Any `.glb` can be dropped in, standing still, and the fan's shape and turning are from `assets/models/fan.glb`.
2. **What users' things do.** The new words, the empty nodes, and clips kept with a form in a drawing. Done when a chair from Blender
   with `play = "sit"` is sat on.
3. **Furniture.** Built, all at once, as the owner asked (2026-12-31): 26 files, with the shapes that were in code. Lines are where the file's shading breaks off.
4. **The pose of 17 bones**, with today's movements and body unchanged behind it. Built. Everyone looks as before; only an elbow's
   bend differs, by up to 7 mm, in someone who runs. The back can bend at the ribs now, and hands at the wrist, which nothing does yet.
5. **The body as a GLB** with its skin and shapes, from the front too. Then walking and running as clips. The body is built: all
   eight people are files in `assets/models`, bent by their bones in `core/people.rs`. They become each other corner by corner, with no
   morph targets. Who sits in a drawing is still made in code. The clips aren't built.
6. **A recorded take** from Motive on the same body.
7. **Live** from OptiTrack.

5, 6 and 7 need 4. None of them needs 2 or 3.

## Risks

- **Lines of a body with a skin.** Hidden lines were made for some hundred sides, and a model from a 3D program has thousands. Ophanim's body
  has 1,616 triangles. Measured on Linux: someone takes 1.1 ms in lines, 0.6 before, and 1.4 ms in Cell and Clay, 2.4 before.
- **The look.** The drawn front is part of Ophanim's character. The owner agreed to the 3D body there (2026-12-30), after
  [a mockup](../../design/mockups/people-3d.html). The faults that shows are put right, and a test holds the body in Play to the drawing. A GLB of the body has to keep to it as well.
- **Two ways at once.** Between 1 and 5 some things are files and others code. It stops being worth it if a step leaves both for the same thing.

## Open

1. Which Motive version, and can it export a short take (FBX and BVH) to try 4 to 6 with?
