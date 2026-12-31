# 3D models from files

Asked for on 2026-12-26. Built in 0.3.0, with other answers to two questions: Ophanim reads
FBX itself, text and binary, so there is no new crate; and a model with more than 20,000 sides is made
coarser, which keeps the way hidden lines are found. GLB came later, with [models and movement](models-and-movement.md). Drop a 3D model on the window and it stands in the room like any
other thing: seen from the front and from above, turned, snapped to, hidden and hiding.

| | |
|---|---|
| **OBJ** first | Plain text and simple to read. Ophanim can do it itself |
| **FBX** second | Not as easy: a closed format in many versions, mostly binary. It needs a library; look at `ufbx` (C, small, well tested) against readers written in Rust. AGENTS.md asks for a reason for each new crate |

- **No materials**: colors, pictures and lights in the file are left out. It takes the ink in Line and Cell, and clay in
  Clay.
- **Size**: FBX says its unit, OBJ doesn't. Ophanim takes the likeliest (m, cm or mm) for something between 5 cm and 20 m,
  shows the size, and it can be typed over as with pictures.
- **Which way is up** also differs: y or z. The likeliest is taken, and the menu can stand it up another way.
- **Lines**: only the outline and sharp edges are drawn, or a chair would be a net of triangles.
- **Large models**: the way hidden lines are found now is made for a few hundred sides. Beyond some thousand, take it from
  the picture of what's near that the [shaders](shaders.md) need; so this comes after them. A limit on sides and file size,
  with a message.
- **Safety**: files from anywhere. Reading one never crashes, however broken it is, and never opens other files it names.
  Fuzz it, as with drawings.
- **Kept** in the drawing itself, as pictures are, so that it can be sent to someone.
- In Play it's a solid block one can stand on and push; no doors or seats.

Done when: a chair and a car from two different programs come in at the right size and way up, from OBJ, then from FBX.
