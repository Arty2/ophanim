# The map, and petting plants

Asked for on 2026-12-26. Built in 0.3.0. Follows [One room](model-space.md).

Changed since: the map shows all of the room, in its middle, from the side that isn't seen, so from the front while the drawing is seen from above, and a
click switches between the two.

## 1. The map shows what's in the window

- What's in sight isn't marked any more: no lighter ground, no dimmer lines around it.
- The map always zooms to the part that's visible in the window. It goes no farther than that, also when zoomed in
  close, so `FARTHER` and `LEAST` in `core/minimap.rs` go, and `Map.sight` with them.
- From above, all of the window's part fits in the circle. On the wall, the map is as wide as what's in sight and
  begins at the wall.
- A click still goes there, which is now only a small step: anything on the map is in sight already.

Done when: zooming and moving the view changes the map with it, and all its lines are equally bright, on the wall, from
above and in Play.

## 2. Things on the map can be recognized

Since the map draws only outer outlines (`around` in `core/minimap.rs`), many things are just a box or a blob. Each gets
back the few lines that say what it is:

| | Lines to bring back |
|---|---|
| Car | The hood, the window sills |
| Person, standing, sitting or a child | The head |
| Chair | The back |
| Sofa | The pillows and the arms |
| Bed | The pillow |
| All others | Look at each beside these, and bring back what it needs: lounge chair, monitor, fan, cat, dog, shelf |
| Strelitzia, monstera, trees | Nothing: they're fine as they are |

- Bringing every inner line back isn't the answer: at this size they ran together. Each model marks the lines that count,
  and the map draws those with the outline.
- The plan view itself draws all lines already and stays as it is.
- All lines keep the width of the map's edge.

Done when: a sheet of all models at the map's size shows what each one is, also turned by 20°.

## 3. Petting the leaves

- Whoever uses a strelitzia or a monstera in Play pets its leaves: they reach out, a hand goes slowly along a leaf and
  back, and the leaf gives way and swings back.
- Now a plant is something to go behind (`Use::Behind` in `core/model.rs`). Petting takes that place. Trees are still
  climbed.
- The hand goes to a leaf they can reach: a child takes a lower one than a grown-up.
- The leaf moves as it does in a breeze (`core/grown.rs`). As it's an answer to a button, it also moves with
  *Reduce motion* on.
- People nobody plays may do it too, now and then, when they stand beside a plant.
- Walking away or using it again ends it. It works from the front and from above.

Done when: a test has a player and a child pet each plant, the hand is on a leaf, and the plant is as before afterwards.

## Along with it

Pictures of the map and of petting to look at, `README.md`, `CHANGELOG.md` and `docs/status.md`, and a test for clicks
on the map and for moving the view across it, which have none.
