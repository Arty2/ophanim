# Play

Asked for on 2026-12-25: a simple physics engine, with gravity, motors and propellers, and a figure that's
walked through the drawing with the remote, as in a game.

It turns a drawing into something to try: does the ball roll off the ramp, can a person get past the table, does the
door hit the chair?

## Play mode

- A **Play** button in the dial starts and stops it. The canvas keeps the drawing as it was: stopping puts everything back, and
  nothing that happened is saved. *Keep this* would take the new places as one step that can be undone.
- Real sizes make it easy to believe: gravity is 9.81 m/s², a person 1.83 m tall.
- Only in the vertical view. In plan there's no gravity, but things still push each other.

## What things do

Set in the object's menu, with an icon on the object while it's set:

| Kind | What it does |
|---|---|
| Fixed (as drawn) | Stays, and others rest on it: floors, walls, ramps |
| Loose | Falls, rolls and pushes; heavier when larger |
| Hinge | Turns about a point: a door, a seesaw, a pendulum |
| Motor | A hinge that turns by itself, at a speed: a wheel, a windmill |
| Slider | Moves back and forth along a line: a lift, a piston |
| Propeller | Pushes what it's on in one direction: a drone, a fan |
| Spring or rope | Joins two things |

The window's bottom is the floor. Its sides can be walls, or open.

## The figure

- **Button 1** on the remote makes the selected standing person playable, as in *Player 1*, and the remote becomes their
  gamepad (the owner's choice, 2026-12-25). Pressed again, it goes back to drawing. A real gamepad does the same, from its first press.
- Held sideways: the arrows walk and climb, A jumps, B sits down, gets in or gets up. 1 and 2 are the two players' (the owner's
  choices, 2026-12-26).
- The person walks at 1.4 m/s, steps up 20 cm by themselves and jumps about 50 cm. Each can be changed, to
  try the space as a child or with a wheelchair.
- The figure needs a few positions for walking, turned and joined from the same Carbon icon or drawn in its manner.

On the keyboard, the owner's choice (2026-12-25): <kbd>W</kbd> <kbd>A</kbd> <kbd>S</kbd> <kbd>D</kbd> walk and climb, <kbd>Space</kbd> jumps and
<kbd>Ctrl</kbd> crouches. What W, A, S and D do today (line width, last two tools; with Shift, scale and versions) stays on the
arrow keys only. <kbd>Space</kbd> and <kbd>Ctrl</kbd> keep their present use (moving the view, shortcuts) while no figure is played.

## How it could be built

- [Rapier](https://rapier.rs) (`rapier2d`, Rust, Apache-2.0) does bodies, joints, motors and a walking character. It fits the
  stack and the license.
- A new part of the core turns the drawing into bodies: rectangles, circles and closed shapes as they are, lines and
  strokes as thin fixed or loose bodies. Pen strokes are simplified first.
- It steps 60 times a second on its own thread and hands the places over. The canvas only draws them.
- Gamepads: Windows' own Windows.Gaming.Input, in `ophanim-win`.

## Steps

1. Play and stop, gravity, fixed and loose. A drawing already does something.
2. The figure, walked with keys, then a gamepad, then the remote (after M3).
3. Hinges and motors, then sliders, propellers, springs and ropes.

## Open

1. "Enzymes" in the request was read as *engines*.
2. Is it for fun and demonstrations, or for checking real things, such as reach and passing by? That decides whether the person or the
   machines come first.
3. Can two people play, with a remote each? Button 1 on the second remote could make a figure Player 2's.
