Your lane: HUD, BORDER, TITLE. You own only src/app/hud.blood. Replace the stub `hud`, which returns the flat picture as a list of Items, first item furthest back. All of the original's positions are for a 1280x720 window: scale them with w/1280 and h/720 (text sizes with h/720).
- The border art (.Border) over the scene.
- Strength bar: backing and fill (setup R ~2470-2500, p2_widgets_update R 5563).
- Area name in the game's own font (area_name_font_update R 5445): black backing 97..232 x 178..191 and glyph pixels in 320x200 coordinates stretched to the window, colour (82,255,82), 9 pixels apart, glyph index = char - 32, pixel r*16+c. Merge neighbouring pixels of a row into one Rect. Without glyphs: a centred Text in the same place.
- Message (p.message while seconds > 0): white, 26 px, centred at the bottom (12 px from the edge), one Text per line for riddles, growing upwards, each with a black shadow 2 px down right; wrap lines that are too long for the window at spaces (estimate 0.5 * size per letter).
- Crosshair: two amber bars, white while p.flash > 0 (setup R ~2540-2590, tick_crosshair_flash R 476).
- Title (intro is .Some(seconds)): dark backdrop and the lines of setup R ~2595-2650 with intro_update R 5348 (the prompt appears after 2.5 s and blinks). Replace "Bevy Port" by "Blood Port". The title covers the crosshair and messages.
- When the game has ended (p.ending): p.status(g) at the top and "R: restart" below the middle, since the original leaves the player without a hint.
Split it into small functions. Colours are 0xAABBGGRR. Unit tests: the bar's width at full, half and zero strength, a glyph row merges into runs, lines grow upwards, the title hides the crosshair, everything scales with the window.
