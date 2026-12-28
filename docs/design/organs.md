# Organs, limbs and bionics

Code: `src/game/medical/{sockets,sever,orders}.rs`, `surgery/`,
`src/game/jobs/care/ordered.rs`, the sheet in `src/game/view/body_sheet.rs`,
the page in `src/render/ui/skills/health.rs`. Numbers: `medical.ron`
(`abilities`, `sever`), `surgery.ron`, `items.ron` (`organ`, `severs`),
`crafting.ron`.

## Sockets

- A body has eleven: brain, two eyes, heart, lungs, liver, stomach, two arms,
  two legs. Each holds one part or none. There are no upgrade slots: a new part
  goes where the old one was, and the old one comes out as an item.
- A part has its own stats (`works` and, for eyes, `night`, in thousandths of
  what people are born with) and its own damage. What people are born with is
  only a part at 1000, so another species can have other parts.
- An eye, arm or leg fits left or right.
- **Damage** lowers what a part does, down to nothing. A limb's wounds are its
  damage.

## What they come to

`Abilities`, whole thousandths, worked out only when a part is hurt, mended,
taken out or put in; never every tick. Of a pair the better counts for more
(eyes 80/20, arms 70/30, legs 40/60, `medical.ron`), so a second bionic adds
less than the first.

| Ability | From | Used for |
|---|---|---|
| Sight, in the dark | eyes | how far crew and enemies see, aim, what the possessed sees unlit |
| Work | arms, a little heart | every job's speed |
| Walking | legs, a little heart | steps; one leg limps, none crawls |
| Stamina | heart | stamina and new blood |
| Breathing | lungs | how much air is enough |
| Clears toxins | liver | poison going away |

With an arm gone that hand holds nothing and nothing takes both hands. With
both gone there is no work.

## Losing a limb

Rare. One hit has to be far beyond a pistol's after armour (`severs` on
rifles, shotguns close up, blasts), on a limb already badly hurt, and then it
is one chance in ten. The limb drops as it was and can go back on; the stump
bleeds hard. A blast destroys it.

## Made parts

- **Salvage** (eye, arm, leg, heart): cheap, 70 to 86% of a grown one.
- **Bionic** (eye, arm, leg, heart, lungs, liver): about 100% badly made, 120%
  usually, 150% at best. What they are made of and who made them decides, as
  for guns ([crafting-choices.md](crafting-choices.md)).
- They are machines: damage lowers them, but they don't bleed, and no bandage,
  medicine or rest helps. A surgeon's repair does.
- Limbs, whole, made or missing, show on the body under its clothes.

## Orders

The Surgery page (in the panel with Skills and Mood; right-click anyone,
**Medical orders**) lists the sockets and a queue: treat every wound, take out,
replace or put in. For a new part the player picks the very item from a table
of what is in stock.

- Anyone in the crew, the dead, and enemies who are down. Taking a grown part
  out of someone upsets the crew.
- Replacing is one operation: open, old part out, new one in, close.
- A surgeon with Medicine 3 fetches the part and tools and does it at a table or
  bed. Until everything is there the order waits, and the page says what for.
- Not while they sleep, fight, are under orders, an alarm is up, or anyone needs
  urgent care.
- A failed step hurts and is tried again; the part is never lost.
- The brain can't be ordered out. Taking out what someone can't live without
  asks once more.
- Whoever is possessed operates by hand, faster, and what they do is struck off
  the same queue.
