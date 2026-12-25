◎ OPHANIM
=========

https://github.com/Arty2/ophanim
Version {{VERSION}} · {{WHEN}} {{DATE}} · build {{BUILD}}

Ophanim is a drawing app for projected walls and floors. You draw things at the size
they will really be, to see and compare them in the room.

This is an early version. Sizes are not real yet: until calibration is added, one pixel
counts as 3 mm.

HOW TO USE
----------
Unpack this folder anywhere and run ophanim.exe. There is no installer.
Windows may say that the program is unknown. If it does, choose "More info", then
"Run anyway".

  Left button        draws
  Right button       erases
  Middle button      drags an object, or the view where there is none
  Middle, held still opens the dial with the tools and colors (or press Home);
                     on an object, brings it to the front, sends it back and so on
  Wheel              zooms; while dragging an object, turns it
  Drop a picture     places it
  F11                full screen
  F12                Debug: what to put in a bug report

All the keys are in the README on the project's page.

Ophanim needs Windows 11 24H2 or later. Once at each start it asks
GitHub whether there is a newer version; this can be turned off under Debug.

CHECK THE DOWNLOAD
------------------
In PowerShell, in the folder with the release zip:

    (Get-FileHash .\{{ZIP}} -Algorithm SHA256).Hash.ToLower()

It must be the same as the SHA-256 GitHub shows beside the zip on the release's page.

CREDITS
-------
Dialectic Acheiropoieton of Heracles Papatheodorou and Claude.
Copyright (C) 2026 Heracles Papatheodorou. Free software under the GNU General Public
License, version 3 (licenses\LICENSE.txt); it comes with NO WARRANTY.
Icons: IBM Carbon, Apache-2.0 (licenses folder).
