# The alarm and fighting

Code: `src/game/defence/`, `src/game/jobs/arms.rs`,
`src/game/pawn_orders/attack.rs`, `src/game/ai/`. Rules: `alarm` in
`assets/defs/handling.ron`.

- **The alarm** (`Alarm`, saved; `GameEngine::set_alarm`) is for all of the
  player's people. Everyone drops their work, but for fighting fires, looking
  after the hurt, eating and lying in bed. Nobody takes other work until it is
  off. Orders the player gave go on.
- **Fighters** have Combat 2 or more (`fighter_level`), or a gun in hand. They
  fetch a gun there is ammunition for, armour, and spare magazines, then stand
  ready and go for the nearest enemy aboard the player's grids.
- **The others shelter** beside a bunk no enemy sees.
- **Shooting** is the combat AI's, alarm or not: whoever holds a loaded gun
  fights enemies in sight, and the unarmed hide from them
  (without the alarm: [reactions.md](reactions.md)).
- **All clear:** what each took for it (`UnderArms::taken`) is put away again.
  Guns they had before stay.
- **Orders,** alarm or not:
  - *Attack* (`PawnOrder::Attack`): go after one enemy until they are down.
    Needs a loaded gun in hand.
  - *Hold this spot* (`PawnOrder::Hold`): go there and stay until ordered
    otherwise, shooting at what comes in sight. They still flee bad air.
  - *Take up arms*: arm as for the alarm, and stay so until *Put the arms
    away*.
