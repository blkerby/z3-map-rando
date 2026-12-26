# MSU-1 music

With music enabled, the patcher includes `patches/src/msu.asm`. Place the ROM, one MSU-1 pack and its numbered PCM files in the same directory with matching names, for example `game.sfc`, `game.msu` and `game-1.pcm`. An empty `.msu` file works for audio. Some vanilla packs include an intro video soundtrack as track 35. Omit that PCM from the play directory to avoid hearing it in Eastern Palace.

At reset the game checks the MSU-1 signature and probes the available tracks. Without MSU-1 the game uses native audio. With MSU-1 it prefers the extended track, then the standard PCM, then the native song. Music disabled selects `disable_music.asm` instead and retains its sound effect exceptions.

## Track selection

Standard PCMs use decimal song IDs 1–34. Track 15 is the Skull Woods overworld variant of 13. Extended dungeon tracks 35–46 and boss tracks 47–58 follow the same dungeon order, starting with Eastern Palace and ending with Ganon's Tower. The dungeon ID selects both. Ganon has his own standard track 31.

| Dungeon | Interior | Boss |
| --- | ---: | ---: |
| Eastern Palace | 35 | 47 |
| Desert Palace | 36 | 48 |
| Agahnim's Tower | 37 | 49 |
| Swamp Palace | 38 | 50 |
| Palace of Darkness | 39 | 51 |
| Misery Mire | 40 | 52 |
| Skull Woods | 41 | 53 |
| Ice Palace | 42 | 54 |
| Tower of Hera | 43 | 55 |
| Thieves' Town | 44 | 56 |
| Turtle Rock | 45 | 57 |
| Ganon's Tower | 46 | 58 |

Track 59 takes over on the stairs to the upper part of Ganon's Tower with its Big Key. Track 60 replaces the Light World theme after the pedestal is pulled. Track 61 replaces the Dark World and dark mountain themes after collecting all seven crystals.

The MSU-1 can save one overworld playback position for up to 1,800 frames. A return to that track within the window fades it back in. The SPC continues playing the corresponding native song silently so game events that wait for song completion keep their native timing.
